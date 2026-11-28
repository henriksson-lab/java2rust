// Native Date / selected fixed-pattern formatter adapters. Only the checked
// producer plan admits this constructor/parse path; arbitrary SDF patterns and
// SOURCE subclasses do not acquire that authority.
impl java_date_boot::JavaDateBootText for JavaString {
    fn units(&self) -> &[u16] { self.units() }
    fn from_units(units: Vec<u16>) -> Self { JavaString::from_units(units) }
}
struct JavaDateProcess {
    environment: std::sync::OnceLock<std::sync::Arc<java_date_environment::JavaDateEnvironment>>,
    source: std::sync::Arc<java_date_boot::JavaDateBootSource<JavaString>>,
    timezone: java_date_environment::JavaDateTimezoneDefaults,
    properties: java_date_boot::JavaDatePropertyStore<JavaString>,
}
fn java_date_process() -> &'static JavaDateProcess {
    static PROCESS: std::sync::OnceLock<JavaDateProcess> = std::sync::OnceLock::new();
    PROCESS.get_or_init(|| {
        let properties = java_date_boot::JavaDatePropertyStore::new();
        use java_date_boot::JavaDateNativeDiscovery;
        let discovery = std::sync::Arc::new(java_date_boot::JavaDateLinuxDiscovery);
        let native = discovery.locale_inputs()
            .unwrap_or_else(|error|panic!("unsupported native Java date boot configuration: {error:?}"));
        properties.initialize_native_properties(&native);
        let source = std::sync::Arc::new(java_date_boot::JavaDateBootSource::new(properties.clone(), discovery));
        let timezone = java_date_environment::JavaDateTimezoneDefaults::new(source.clone());
        JavaDateProcess { environment: std::sync::OnceLock::new(), source, timezone, properties }
    })
}
fn java_date_environment() -> std::sync::Arc<java_date_environment::JavaDateEnvironment> {
    let process = java_date_process();
    process.environment.get_or_init(|| {
        let defaults = process.properties.locale_defaults()
            .unwrap_or_else(|error|panic!("unsupported native Java default Locale: {error:?}"));
        std::sync::Arc::new(java_date_environment::JavaDateEnvironment::new_with_shared_defaults(
            defaults, process.source.clone(), process.timezone.clone()))
    }).clone()
}
fn java_date_now_millis() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as i64,
        Err(error) => (error.duration().as_millis() as i64).wrapping_neg(),
    }
}
fn java_date_calendar_policy(profile: &java_date_runtime::format_profile::FormatProfile)
    -> java_fixed_date_format::JavaFixedDateCalendar
{
    use java_fixed_date_format::JavaFixedDateCalendar as Policy;
    if profile.calendar_kind.iter().copied().eq("gregory".encode_utf16()) { return Policy::Gregorian; }
    if profile.calendar_kind.iter().copied().eq("buddhist".encode_utf16()) { return Policy::Buddhist; }
    if profile.calendar_kind.iter().copied().eq("japanese".encode_utf16()) {
        // JapaneseImperialCalendar's currentEra is a class-initialization
        // observation of raw Era.getSince(NO_TIMEZONE) and the actual clock.
        static CURRENT_ERA_START: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
        let year = *CURRENT_ERA_START.get_or_init(|| {
            java_date_runtime::format_profile::FormatProfileData::bundled().japanese_eras()
                .iter().filter(|era|era.since_millis < java_date_now_millis()).last()
                .expect("unsupported Japanese initialization before the first pinned era").since_date[0]
        });
        return Policy::Japanese { era_start_year: year };
    }
    panic!("unsupported native Java date calendar policy")
}
struct JavaDateTextLeaves;
impl java_fixed_date_format::JavaFixedDateTextLeaves for JavaDateTextLeaves {
    fn decimal_digit(&self, unit: u16) -> Option<u8> { java_date_numeric::java_numeric_decimal_digit(unit) }
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool {
        left.len() == right.len() && java_case_insensitive_string_difference(
            &JavaUtf16::from_units(left.to_vec()), &JavaUtf16::from_units(right.to_vec())) == 0
    }
}

pub struct JavaSimpleDateFormat {
    formatter: java_fixed_date_format::JavaFixedDateFormatter,
}
impl JavaSimpleDateFormat {
    pub fn new_cli_fixed() -> Self {
        let environment = java_date_environment();
        let snapshot = environment.capture_format_defaults()
            .unwrap_or_else(|error|panic!("unsupported native Java date defaults: {error:?}"));
        let profiles = java_date_boot::java_date_exact_profiles(&snapshot.locale)
            .unwrap_or_else(|error|panic!("unsupported native Java date locale resolution: {error:?}"));
        let calendar = java_date_calendar_policy(profiles.format);
        Self { formatter: java_fixed_date_format::JavaFixedDateFormatter::new_resolved(
            environment, snapshot, profiles.symbols, profiles.format, calendar) }
    }
    pub fn parse_result(&self, input: Option<JavaString>) -> Result<JavaUtilDate, JavaException> {
        let input = input.ok_or_else(||JavaException::new("NullPointerException",
            "Cannot invoke \"String.length()\" because \"text\" is null"))?;
        match self.formatter.parse_millis(input.units(), &JavaDateTextLeaves) {
            Ok((millis, _)) => Ok(JavaUtilDate::new(millis)),
            Err(java_fixed_date_parser::FixedDateParserError::Parse(failure)) =>
                Err(JavaException::from_text_parse_failure(&JavaUtf16::from_units(input.units().to_vec()),
                    i32::try_from(failure.error_offset).expect("Java text length"))),
            Err(error) => panic!("unsupported native Java date parser configuration: {error:?}"),
        }
    }
}
struct JavaDateCurrentTextZone;
fn java_date_custom_zone_name(offset_millis: i32) -> Vec<u16> {
    // ZoneInfoFile.toCustomID first truncates milliseconds to whole seconds;
    // only then does it select the sign (negative sub-second values become +0).
    let seconds = i64::from(offset_millis / 1_000);
    let sign = if seconds < 0 { '-' } else { '+' };
    let seconds = seconds.abs();
    let mut text = format!("GMT{sign}{:02}:{:02}", seconds / 3_600, (seconds / 60) % 60);
    if seconds % 60 != 0 { text.push_str(&format!(":{:02}", seconds % 60)); }
    text.encode_utf16().collect()
}
impl java_util_date_core::JavaUtilDateTextEnvironment for JavaDateCurrentTextZone {
    type Error = java_date_environment::JavaDateConfigurationError;
    fn date_text_zone(&self, epoch_millis: i64)
        -> Result<java_util_date_core::JavaUtilDateZoneText, Self::Error>
    {
        use java_date_environment::JavaDateZoneSelection as Zone;
        use java_date_runtime::{DateData, ZoneField};
        let zone = java_date_process().timezone.current_default_timezone()?;
        let offsets = zone.offsets(epoch_millis, java_date_runtime::legacy_zone::OffsetMode::Utc);
        let name = match &zone {
            Zone::Fixed { id, .. } => id.encode_utf16().collect(),
            Zone::Legacy { profile } => {
                let symbols = DateData::bundled().exact_java_locale_key("en_US").expect("US Date text profile");
                let mut id = profile.id();
                let row = loop {
                    if let Some(row) = symbols.zone_rows().find(|row|row.field(ZoneField::Id).iter().copied().eq(id.encode_utf16())) { break Some(row); }
                    match java_date_runtime::legacy_zone::LegacyZoneData::bundled().exact_alias(id) {
                        Some(alias) => id = alias,
                        None => break None,
                    }
                };
                match row {
                    Some(row) => row.field(if offsets.dst != 0 { ZoneField::DaylightShort } else { ZoneField::StandardShort }).to_vec(),
                    None => java_date_custom_zone_name(profile.raw_offset().wrapping_add(
                        if offsets.dst != 0 { profile.dst_savings() } else { 0 })),
                }
            }
        };
        Ok(java_util_date_core::JavaUtilDateZoneText { offset_millis: offsets.raw.wrapping_add(offsets.dst), short_name_utf16: name })
    }
}
impl JavaUtilDate {
    pub fn new_now() -> Self { Self::new(java_date_now_millis()) }
    pub fn java_sync_original_reference(&self) -> Self { self.java_original_reference() }
    pub fn java_original_class_name(&self) -> &'static str { "java.util.Date" }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        &["java.lang.Object", "java.io.Serializable", "java.lang.Cloneable", "java.lang.Comparable"]
    }
    pub fn java_object_to_string_utf16(&self) -> Vec<u16> {
        self.to_string_utf16_with_zone(&JavaDateCurrentTextZone)
            .unwrap_or_else(|error|panic!("unsupported native Date text configuration: {error:?}"))
    }
    pub fn to_string(&self) -> JavaString { JavaString::from_units(self.java_object_to_string_utf16()) }
}
