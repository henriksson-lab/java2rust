use super::java_date_environment::*;
use java_text_case_runtime::locale::Locale;
use java_text_case_runtime::locale_defaults::Category;
use std::sync::{Arc, Mutex, Weak, atomic::{AtomicUsize, Ordering}};

struct Source {
    zone_reads: AtomicUsize,
    format_reads: AtomicUsize,
}
impl JavaDatePropertySource for Source {
    fn format_locale_candidate(&self, _: &Locale) -> Result<Locale, JavaDateConfigurationError> {
        self.format_reads.fetch_add(1, Ordering::SeqCst);
        Ok(Locale::FRANCE)
    }
    fn timezone_candidate(&self) -> Result<JavaDateZoneSelection, JavaDateConfigurationError> {
        self.zone_reads.fetch_add(1, Ordering::SeqCst);
        JavaDateZoneSelection::exact_id("UTC")
    }
}
fn source() -> Arc<Source> {
    Arc::new(Source { zone_reads: AtomicUsize::new(0), format_reads: AtomicUsize::new(0) })
}

#[test]
fn timezone_only_owner_never_reads_locale_and_keeps_source_alive() {
    let source = source();
    let weak_source = Arc::downgrade(&source);
    let zone = JavaDateTimezoneDefaults::new(source.clone());
    let alias = zone.clone();
    assert_eq!(source.zone_reads.load(Ordering::SeqCst), 0);
    zone.set_timezone_selection(JavaDateZoneSelection::exact_id("US/Eastern").unwrap());
    assert_eq!(alias.current_default_timezone().unwrap().id(), "US/Eastern");
    assert_eq!(source.zone_reads.load(Ordering::SeqCst), 0);
    alias.clear_timezone_selection();
    assert_eq!(zone.current_default_timezone().unwrap().id(), "UTC");
    assert_eq!(source.zone_reads.load(Ordering::SeqCst), 1);
    assert_eq!(source.format_reads.load(Ordering::SeqCst), 0);
    drop(source); drop(zone);
    assert!(weak_source.upgrade().is_some());
    assert_eq!(alias.current_default_timezone().unwrap().id(), "UTC");
    drop(alias);
    assert!(weak_source.upgrade().is_none());
}

#[test]
fn late_locale_environment_reuses_exact_process_timezone_state() {
    let source = source();
    let zone = JavaDateTimezoneDefaults::new(source.clone());
    assert_eq!(zone.current_default_timezone().unwrap().id(), "UTC");
    zone.set_timezone_selection(JavaDateZoneSelection::exact_id("Cuba").unwrap());
    let env = JavaDateEnvironment::new_with_timezone(Locale::US, source.clone(), zone.clone());
    assert!(env.initialized_locale_category(Category::Format).is_none());
    assert_eq!(source.format_reads.load(Ordering::SeqCst), 0);
    assert_eq!(env.current_default_timezone().unwrap().id(), "Cuba");
    assert_eq!(source.zone_reads.load(Ordering::SeqCst), 1);
    let snapshot = env.capture_format_defaults().unwrap();
    assert!(snapshot.locale.java_identity_eq(&Locale::FRANCE));
    assert_eq!(source.format_reads.load(Ordering::SeqCst), 1);
    env.timezone_defaults().set_timezone_selection(JavaDateZoneSelection::exact_id("Asia/Shanghai").unwrap());
    assert_eq!(zone.current_default_timezone().unwrap().id(), "Asia/Shanghai");
    assert_eq!(env.current_default_timezone().unwrap().id(), "Asia/Shanghai");
    drop(env);
    assert_eq!(snapshot.timezone.id(), "Cuba");
}

struct ResetSource {
    owner: Mutex<Weak<JavaDateTimezoneDefaults>>,
    reads: AtomicUsize,
    fail_first: bool,
}
impl JavaDatePropertySource for ResetSource {
    fn format_locale_candidate(&self, _: &Locale) -> Result<Locale, JavaDateConfigurationError> {
        panic!("timezone-only initialization must not request a locale")
    }
    fn timezone_candidate(&self) -> Result<JavaDateZoneSelection, JavaDateConfigurationError> {
        if self.reads.fetch_add(1, Ordering::SeqCst) == 0 {
            self.owner.lock().unwrap().upgrade().unwrap().clear_timezone_selection();
            if self.fail_first { return Err(JavaDateConfigurationError::UnsupportedProfile("obsolete zone input")); }
            return JavaDateZoneSelection::exact_id("UTC");
        }
        JavaDateZoneSelection::exact_id("America/New_York")
    }
}
#[test]
fn timezone_only_reset_retries_obsolete_value_and_error_without_held_lock() {
    for fail_first in [false, true] {
        let source = Arc::new(ResetSource { owner: Mutex::new(Weak::new()), reads: AtomicUsize::new(0), fail_first });
        let zone = Arc::new(JavaDateTimezoneDefaults::new(source.clone()));
        *source.owner.lock().unwrap() = Arc::downgrade(&zone);
        let alias = zone.as_ref().clone();
        assert_eq!(alias.current_default_timezone().unwrap().id(), "America/New_York");
        assert_eq!(source.reads.load(Ordering::SeqCst), 2);
        assert_eq!(zone.current_default_timezone().unwrap().id(), "America/New_York");
        assert_eq!(source.reads.load(Ordering::SeqCst), 2);
    }
}
