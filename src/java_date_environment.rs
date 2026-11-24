// java2rust-runtime-bundle: java-text-case
// java2rust-runtime-bundle: java-date
// Internal platform state, not a Java Locale/TimeZone/SimpleDateFormat facade.
// A supplied profile is an explicit embedding/test seam. Ordinary Linux/JDK
// startup and locale resource resolution require separate verified adapters.
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::{Category, LocaleDefaults, NullDefault};
use java_date_runtime::legacy_zone::{LegacyZone, LegacyZoneData, OffsetMode, ZoneOffsets};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JavaDateConfigurationError {
    UnknownLegacyZone(String),
    UnsupportedProfile(&'static str),
}

/// Immutable selected configuration, not a fabricated Java TimeZone owner.
/// Exact aliases retain their own ID spelling and their original profile.
#[derive(Clone)]
pub enum JavaDateZoneSelection {
    Legacy { profile: LegacyZone<'static> },
    Fixed { id: std::sync::Arc<str>, raw_offset_millis: i32 },
}

impl JavaDateZoneSelection {
    pub fn exact_id(id: &str) -> Result<Self, JavaDateConfigurationError> {
        LegacyZoneData::bundled().exact_zone(id).map(|profile| Self::Legacy { profile })
            .ok_or_else(|| JavaDateConfigurationError::UnknownLegacyZone(id.to_owned()))
    }
    /// An already-resolved fixed GMT configuration. The boot adapter owns Java
    /// parsing/normalization; this operation grants no Java TimeZone birth.
    pub fn from_resolved_fixed_offset(id: String, raw_offset_millis: i32) -> Self {
        Self::Fixed { id: id.into(), raw_offset_millis }
    }
    pub fn id(&self) -> &str {
        match self { Self::Legacy { profile } => profile.id(), Self::Fixed { id, .. } => id }
    }
    pub fn offsets(&self, millis: i64, mode: OffsetMode) -> ZoneOffsets {
        match self {
            Self::Legacy { profile } => profile.offsets(millis, mode),
            Self::Fixed { raw_offset_millis, .. } => ZoneOffsets { raw: *raw_offset_millis, dst: 0 },
        }
    }
}

/// Reads/normalization execute outside coordinator locks. Implementations must
/// return genuinely resolved platform metadata; unsupported configuration is
/// not a date-parse failure. FORMAT is deliberately lazy and independent of
/// DISPLAY. The generic snapshot supplies Java's category-property defaults.
pub trait JavaDatePropertySource: Send + Sync {
    fn format_locale_candidate(&self, generic: &Locale)
        -> Result<Locale, JavaDateConfigurationError>;
    fn timezone_candidate(&self) -> Result<JavaDateZoneSelection, JavaDateConfigurationError>;
}

pub struct JavaDateBootProfile {
    pub generic_locale: Locale,
    pub format_locale: Locale,
    pub timezone: JavaDateZoneSelection,
}

impl JavaDatePropertySource for JavaDateBootProfile {
    fn format_locale_candidate(&self, _: &Locale) -> Result<Locale, JavaDateConfigurationError> {
        Ok(self.format_locale.clone())
    }
    fn timezone_candidate(&self) -> Result<JavaDateZoneSelection, JavaDateConfigurationError> {
        Ok(self.timezone.clone())
    }
}

pub struct JavaDateEnvironment {
    locales: LocaleDefaults,
    source: std::sync::Arc<dyn JavaDatePropertySource>,
    timezone: std::sync::Mutex<JavaDateZoneState>,
}

struct JavaDateZoneState {
    selection: Option<JavaDateZoneSelection>,
    generation: u64,
}

#[derive(Clone)]
pub struct JavaDateFormatDefaultsSnapshot {
    pub locale: Locale,
    pub timezone: JavaDateZoneSelection,
}

impl JavaDateEnvironment {
    pub fn new(generic: Locale, source: std::sync::Arc<dyn JavaDatePropertySource>) -> Self {
        Self { locales: LocaleDefaults::new(generic), source,
            timezone: std::sync::Mutex::new(JavaDateZoneState { selection: None, generation: 0 }) }
    }
    pub fn from_boot_profile(profile: JavaDateBootProfile) -> Self {
        Self::new(profile.generic_locale.clone(), std::sync::Arc::new(profile))
    }
    pub fn generic_locale_snapshot(&self) -> Locale { self.locales.generic() }
    pub fn initialized_locale_category(&self, category: Category) -> Option<Locale> {
        self.locales.category_if_initialized(category)
    }
    pub fn format_locale_snapshot(&self) -> Result<Locale, JavaDateConfigurationError> {
        if let Some(locale) = self.locales.category_if_initialized(Category::Format) {
            return Ok(locale);
        }
        let candidate = self.source.format_locale_candidate(&self.locales.generic());
        if let Some(locale) = self.locales.category_if_initialized(Category::Format) {
            return Ok(locale);
        }
        let candidate = candidate?;
        Ok(self.locales.initialize_category_if_unset(Category::Format, candidate))
    }
    pub fn current_default_timezone(&self)
        -> Result<JavaDateZoneSelection, JavaDateConfigurationError>
    {
        loop {
            let generation = {
                let state = self.timezone.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(zone) = &state.selection { return Ok(zone.clone()); }
                state.generation
            };
            let candidate = self.source.timezone_candidate();
            let mut state = self.timezone.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(zone) = &state.selection { return Ok(zone.clone()); }
            // A reset invalidates an in-flight property read, including an
            // obsolete configuration failure. Retry outside the state lock.
            if generation != state.generation { continue; }
            let candidate = candidate?;
            state.selection = Some(candidate.clone());
            return Ok(candidate);
        }
    }
    pub fn capture_format_defaults(&self)
        -> Result<JavaDateFormatDefaultsSnapshot, JavaDateConfigurationError>
    {
        // Mirrors the fixed formatter's locale-then-calendar-zone selection.
        let locale = self.format_locale_snapshot()?;
        let timezone = self.current_default_timezone()?;
        Ok(JavaDateFormatDefaultsSnapshot { locale, timezone })
    }
    pub fn set_generic_locale(&self, locale: Option<Locale>) -> Result<(), NullDefault> {
        self.locales.set_generic(locale)
    }
    pub fn set_locale_category(&self, category: Option<Category>, locale: Option<Locale>)
        -> Result<(), NullDefault>
    {
        self.locales.set_category(category, locale)
    }
    /// Internal configuration operation. This is not Java TimeZone.setDefault,
    /// whose cloning/null-reset/permission behavior needs its own adapter.
    pub fn set_timezone_selection(&self, zone: JavaDateZoneSelection) {
        let mut state = self.timezone.lock().unwrap_or_else(|p| p.into_inner());
        state.generation = state.generation.wrapping_add(1);
        state.selection = Some(zone);
    }
    pub fn clear_timezone_selection(&self) {
        let mut state = self.timezone.lock().unwrap_or_else(|p| p.into_inner());
        state.generation = state.generation.wrapping_add(1);
        state.selection = None;
    }
}
