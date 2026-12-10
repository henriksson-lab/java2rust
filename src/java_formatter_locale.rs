// java2rust-runtime-bundle: java-date

fn java_formatter_default_zero_digit() -> u16 {
    use java_text_case_runtime::locale_defaults::Category;

    let properties = java_native_locale_properties().unwrap_or_else(|error| {
        panic!("unsupported native formatter locale properties: {error:?}")
    });
    let locale = properties
        .locale_defaults()
        .and_then(|defaults| {
            defaults.category_with(Category::Format, |generic| {
                properties.category_locale(Category::Format, generic)
            })
        })
        .unwrap_or_else(|error| panic!("unsupported native formatter FORMAT locale: {error:?}"));
    java_formatter_explicit_zero_digit(Some(locale))
}

fn java_formatter_explicit_zero_digit(
    locale: Option<java_text_case_runtime::locale::Locale>,
) -> u16 {
    let Some(locale) = locale else {
        return u16::from(b'0');
    };
    let units = locale.to_string_units();
    let profile = String::from_utf16(&units)
        .ok()
        .and_then(|key| java_date_runtime::DateData::bundled().exact_java_locale_key(&key));
    profile
        .unwrap_or_else(|| panic!("unsupported native formatter locale profile: {units:?}"))
        .zero_digit()
}
