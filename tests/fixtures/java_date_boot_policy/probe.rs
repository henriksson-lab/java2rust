use super::java_date_boot::*;
use super::java_date_environment::JavaDateZoneSelection;
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::Category;
use std::sync::Arc;
#[derive(Clone)]
struct Header(Arc<[u16]>);
impl JavaDateBootText for Header {
    fn units(&self) -> &[u16] {
        &self.0
    }
    fn from_units(u: Vec<u16>) -> Self {
        Self(u.into())
    }
}
fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn hex(u: &[u16]) -> String {
    u.iter()
        .map(|n| format!("{n:x}"))
        .collect::<Vec<_>>()
        .join(",")
}
fn properties(p: &JavaDatePropertyStore<Header>, phase: &str) {
    for key in [
        "user.language",
        "user.script",
        "user.country",
        "user.variant",
        "user.extensions",
        "user.region",
        "user.language.format",
        "user.script.format",
        "user.country.format",
        "user.variant.format",
        "user.extensions.format",
        "user.language.display",
        "user.script.display",
        "user.country.display",
        "user.variant.display",
        "user.extensions.display",
        "user.timezone",
    ] {
        println!(
            "property\t{phase}\t{key}\t{}",
            p.get(&units(key))
                .map(|s| hex(s.units()))
                .unwrap_or_else(|| "<null>".into())
        );
    }
}
fn locale(name: &str, l: &Locale) {
    println!(
        "locale\t{name}\tkeyhex={}\tlanguage={}\tscript={}\tcountry={}\tvariant={}",
        hex(&l.to_string_units()),
        hex(l.language()),
        hex(l.script()),
        hex(l.country()),
        hex(l.variant())
    );
}
pub fn run() {
    let p = JavaDatePropertyStore::<Header>::new();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    for a in &args {
        if let Some((k, v)) = a.strip_prefix("-D").and_then(|s| s.split_once('=')) {
            p.set(units(k), Header::from_units(units(v)));
        }
    }
    let env = JavaDateBootSource::new(p.clone(), Arc::new(JavaDateLinuxDiscovery))
        .initialize_environment()
        .unwrap();
    properties(&p, "before");
    let generic = env.generic_locale_snapshot();
    let lazy = args.iter().any(|s| s == "lazy");
    if lazy {
        p.set(
            units("user.language.format"),
            Header::from_units(units("fr")),
        );
        p.set(
            units("user.country.format"),
            Header::from_units(units("FR")),
        );
    }
    let format = env.format_locale_snapshot().unwrap();
    let display = p.category_locale(Category::Display, &generic).unwrap();
    println!(
        "identity\tgeneric-format={}\tgeneric-display={}\tformat-display={}\tgeneric-US={}\tformat-US={}",
        generic.java_identity_eq(&format),
        generic.java_identity_eq(&display),
        format.java_identity_eq(&display),
        generic.java_identity_eq(&Locale::US),
        format.java_identity_eq(&Locale::US)
    );
    let zone = env.current_default_timezone().unwrap();
    let (raw, savings) = match &zone {
        JavaDateZoneSelection::Legacy { profile } => (profile.raw_offset(), profile.dst_savings()),
        JavaDateZoneSelection::Fixed {
            raw_offset_millis, ..
        } => (*raw_offset_millis, 0),
    };
    println!("zone\tid={}\traw={}\tsavings={}", zone.id(), raw, savings);
    locale("generic", &generic);
    locale("format", &format);
    locale("display", &display);
    if lazy {
        p.set(
            units("user.language.format"),
            Header::from_units(units("sv")),
        );
        p.set(
            units("user.country.format"),
            Header::from_units(units("SE")),
        );
        locale(
            "format-after-property",
            &env.format_locale_snapshot().unwrap(),
        );
    }
    properties(&p, "after");
}
