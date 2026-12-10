// Retained state for the selected lenient GregorianCalendar in UTC.
// Rust Clone copies the Calendar reference. Date ingress snapshots its
// milliseconds, and each Date egress creates a new reference.

#[derive(Clone, Copy)]
pub enum JavaUtcCalendarField {
    Year,
    Month,
    DayOfMonth,
    HourOfDay,
    Minute,
    Second,
    Millisecond,
}

#[derive(Clone, Copy)]
pub enum JavaUtcCalendarAdjustment {
    Hour,
    Minute,
}

struct JavaUtcCalendarState {
    fields: java_hybrid_calendar::JavaHybridCalendarFields,
    month_zero: i32,
    bce: bool,
    instant: Option<i64>,
}

impl JavaUtcCalendarState {
    fn cleared() -> Self {
        Self {
            fields: java_hybrid_calendar::JavaHybridCalendarFields {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                millisecond: 0,
            },
            month_zero: 0,
            bce: false,
            instant: None,
        }
    }

    fn from_millis(millis: i64) -> Self {
        let fields = java_hybrid_calendar::java_hybrid_calendar_fields_from_epoch_millis(millis, 0);
        Self {
            fields,
            month_zero: fields.month - 1,
            bce: fields.year <= 0,
            instant: Some(millis),
        }
    }

    fn complete(&mut self) -> i64 {
        if let Some(millis) = self.instant {
            return millis;
        }
        let mut fields = self.fields;
        fields.year = fields.year.wrapping_add(self.month_zero.div_euclid(12));
        fields.month = self.month_zero.rem_euclid(12) + 1;
        let millis = java_hybrid_calendar::java_hybrid_calendar_epoch_millis(fields, 0);
        *self = Self::from_millis(millis);
        millis
    }

    fn set(&mut self, field: JavaUtcCalendarField, value: i32) {
        match field {
            JavaUtcCalendarField::Year => {
                self.fields.year = if self.bce {
                    1i32.wrapping_sub(value)
                } else {
                    value
                }
            }
            JavaUtcCalendarField::Month => self.month_zero = value,
            JavaUtcCalendarField::DayOfMonth => self.fields.day = value,
            JavaUtcCalendarField::HourOfDay => self.fields.hour = value,
            JavaUtcCalendarField::Minute => self.fields.minute = value,
            JavaUtcCalendarField::Second => self.fields.second = value,
            JavaUtcCalendarField::Millisecond => self.fields.millisecond = value,
        }
        self.instant = None;
    }

    fn get(&mut self, field: JavaUtcCalendarField) -> i32 {
        self.complete();
        match field {
            JavaUtcCalendarField::Year if self.bce => 1 - self.fields.year,
            JavaUtcCalendarField::Year => self.fields.year,
            JavaUtcCalendarField::Month => self.month_zero,
            JavaUtcCalendarField::DayOfMonth => self.fields.day,
            JavaUtcCalendarField::HourOfDay => self.fields.hour,
            JavaUtcCalendarField::Minute => self.fields.minute,
            JavaUtcCalendarField::Second => self.fields.second,
            JavaUtcCalendarField::Millisecond => self.fields.millisecond,
        }
    }
}

#[derive(Clone)]
pub struct JavaUtcCalendar(std::sync::Arc<std::sync::Mutex<JavaUtcCalendarState>>);

impl JavaReferenceIdentity for JavaUtcCalendar {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.0).cast()
    }
}

impl JavaUtcCalendar {
    fn from_millis(millis: i64) -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(
            JavaUtcCalendarState::from_millis(millis),
        )))
    }

    pub fn new_current() -> Self {
        Self::from_millis(java_date_now_millis())
    }

    fn state(&self) -> std::sync::MutexGuard<'_, JavaUtcCalendarState> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn clear(&self) {
        *self.state() = JavaUtcCalendarState::cleared();
    }

    pub fn set(&self, field: JavaUtcCalendarField, value: i32) {
        self.state().set(field, value);
    }

    pub fn add(&self, field: JavaUtcCalendarAdjustment, amount: i32) {
        if amount == 0 {
            return;
        }
        let unit = match field {
            JavaUtcCalendarAdjustment::Hour => 3_600_000,
            JavaUtcCalendarAdjustment::Minute => 60_000,
        };
        let mut state = self.state();
        let millis = state.complete().wrapping_add(i64::from(amount) * unit);
        *state = JavaUtcCalendarState::from_millis(millis);
    }

    pub fn get(&self, field: JavaUtcCalendarField) -> i32 {
        self.state().get(field)
    }

    pub fn get_time(&self) -> JavaUtilDate {
        JavaUtilDate::new(self.state().complete())
    }

    pub fn set_time(&self, input: Option<&JavaUtilDate>) -> Result<(), JavaException> {
        let input = input
            .ok_or_else(|| JavaException::new("NullPointerException", "date must not be null"))?;
        let millis = input.get_time();
        *self.state() = JavaUtcCalendarState::from_millis(millis);
        Ok(())
    }
}
