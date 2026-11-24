// Retained native java.util.Date state, independent of defaults and facades.
// Rust Clone retains a reference; Java clone creates a distinct Date with the
// same millis. Value equality/hash follow Date, while identity is explicit.
// The caller supplies a genuine current timezone/name leaf for every text call.

#[derive(Clone)]
pub struct JavaUtilDate {
    millis: std::sync::Arc<std::sync::Mutex<i64>>,
}

/// A single current-zone observation for this Date text operation. The short
/// name is TimeZone.getDisplayName(actual daylight, SHORT, Locale.US), rather
/// than a locale default or an invented abbreviation derived from an offset.
pub struct JavaUtilDateZoneText {
    pub offset_millis: i32,
    pub short_name_utf16: Vec<u16>,
}

pub trait JavaUtilDateTextEnvironment {
    type Error;
    fn date_text_zone(&self, epoch_millis: i64) -> Result<JavaUtilDateZoneText, Self::Error>;
}

impl JavaUtilDate {
    pub fn new(epoch_millis: i64) -> Self {
        Self { millis: std::sync::Arc::new(std::sync::Mutex::new(epoch_millis)) }
    }

    pub fn get_time(&self) -> i64 {
        *self.millis.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_time(&self, epoch_millis: i64) {
        *self.millis.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = epoch_millis;
    }

    pub fn java_clone(&self) -> Self { Self::new(self.get_time()) }
    pub fn java_original_reference(&self) -> Self { self.clone() }
    pub fn java_reference_identity(&self) -> *const () { std::sync::Arc::as_ptr(&self.millis).cast() }
    pub fn same_reference(&self, other: &Self) -> bool { std::sync::Arc::ptr_eq(&self.millis, &other.millis) }

    pub fn java_object_equals(&self, other: Option<&Self>) -> bool {
        other.is_some_and(|other| self.same_reference(other) || self.get_time() == other.get_time())
    }

    pub fn java_object_hash_code(&self) -> i32 {
        let bits = self.get_time() as u64;
        (bits ^ (bits >> 32)) as i32
    }

    pub fn to_string_utf16_with_zone<E: JavaUtilDateTextEnvironment>(
        &self,
        environment: &E,
    ) -> Result<Vec<u16>, E::Error> {
        // No Date state lock crosses the injected leaf: its default lookup may
        // invoke application code or otherwise reenter retained Date operations.
        let epoch_millis = self.get_time();
        let zone = environment.date_text_zone(epoch_millis)?;
        let fields = java_hybrid_calendar_fields_from_epoch_millis(epoch_millis, zone.offset_millis);
        let weekday = java_calendar_weekday_from_epoch_millis(epoch_millis, zone.offset_millis);
        let weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let prefix = format!("{} {} {:02} {:02}:{:02}:{:02} ", weekdays[usize::from(weekday)],
            months[fields.month as usize - 1], fields.day, fields.hour, fields.minute, fields.second);
        let mut result: Vec<u16> = prefix.encode_utf16().collect();
        result.extend_from_slice(&zone.short_name_utf16);
        result.push(u16::from(b' '));
        // JulianCalendar.Date.getYear is the positive era year. Date.toString
        // appends that integer directly, with neither zero padding nor BC text.
        let year = if fields.year <= 0 { 1 - i64::from(fields.year) } else { i64::from(fields.year) };
        result.extend(year.to_string().encode_utf16());
        Ok(result)
    }
}

impl std::fmt::Debug for JavaUtilDate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("JavaUtilDate")
            .field("identity", &self.java_reference_identity())
            .field("millis", &self.get_time()).finish()
    }
}

impl PartialEq for JavaUtilDate {
    fn eq(&self, other: &Self) -> bool { self.java_object_equals(Some(other)) }
}
impl Eq for JavaUtilDate {}
