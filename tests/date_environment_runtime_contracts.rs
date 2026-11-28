#[path = "common/mod.rs"]
mod common;

#[test]
fn date_environment_retains_default_snapshots_and_releases_locks_before_property_reads() {
    let rust=format!("mod java_process_locale {{\n{}\n}}\nmod java_process_locale_linux {{\n{}\n}}\n{}\nmod java_date_boot {{\n{}\n}}",
        include_str!("../src/java_process_locale.rs"),
        include_str!("../src/java_process_locale_linux.rs"),
        new_java2rust::RuntimeSupport::NativeDateEnvironment.emit_rust(),
        include_str!("../src/java_date_boot.rs"));
    let required=new_java2rust::runtime_assets::RuntimeBundle::required_by_rust(&rust)
        .collect::<Vec<_>>();
    assert_eq!(required,[new_java2rust::runtime_assets::RuntimeBundle::JavaTextCase,
        new_java2rust::runtime_assets::RuntimeBundle::JavaDate]);
    common::cargo_verify_generated_modules_with_expected_tests("date_environment_state",vec![common::GeneratedCrateModule {
        name:"environment",
        rust,
        tests:r#"
mod environment_probe {
 use super::java_date_environment::*;
 use java_text_case_runtime::locale::Locale;
 use java_text_case_runtime::locale_defaults::{Category,NullDefault};
 use java_date_runtime::legacy_zone::{OffsetMode,ZoneOffsets};
 use std::sync::{Arc,Mutex,Weak,atomic::{AtomicUsize,Ordering}};

 struct Source {
  format_reads:AtomicUsize,zone_reads:AtomicUsize,
  format:Locale,zone:Mutex<JavaDateZoneSelection>,
 }
 impl JavaDatePropertySource for Source {
  fn format_locale_candidate(&self,generic:&Locale)->Result<Locale,JavaDateConfigurationError>{
   assert!(generic.java_identity_eq(&Locale::US));
   self.format_reads.fetch_add(1,Ordering::SeqCst);Ok(self.format.clone())
  }
  fn timezone_candidate(&self)->Result<JavaDateZoneSelection,JavaDateConfigurationError>{
   self.zone_reads.fetch_add(1,Ordering::SeqCst);Ok(self.zone.lock().unwrap().clone())
  }
 }
 fn source()->Arc<Source>{Arc::new(Source{
  format_reads:AtomicUsize::new(0),zone_reads:AtomicUsize::new(0),
  format:Locale::factory_resolved_parts(&[102,114],&[],&[70,82],&[],&[]),
  zone:Mutex::new(JavaDateZoneSelection::exact_id("US/Eastern").unwrap()),
 })}

 #[derive(Clone)]
 struct Header(Arc<[u16]>);
 impl super::java_process_locale::JavaProcessText for Header {
  fn units(&self)->&[u16] { &self.0 }
  fn from_units(value:Vec<u16>)->Self { Self(value.into()) }
 }
 fn units(value:&str)->Vec<u16> {value.encode_utf16().collect()}
 fn put(properties:&super::java_process_locale::JavaProcessProperties<Header>,key:&str,value:&str) {
  properties.set(units(key),Header(units(value).into()));
 }
 #[test] fn process_generic_capture_is_shared_but_categories_and_timezone_remain_lazy(){
  use super::java_process_locale::JavaProcessProperties;
  let properties=JavaProcessProperties::new();
  put(&properties,"user.language","en");put(&properties,"user.country","US");
  let retained=properties.get(&units("user.language")).unwrap();
  let alias=properties.clone();
  assert!(Arc::ptr_eq(&retained.0,&alias.get(&units("user.language")).unwrap().0));
  let defaults=properties.locale_defaults().unwrap();
  assert!(Arc::ptr_eq(&defaults,&alias.locale_defaults().unwrap()));
  put(&alias,"user.language","tr");put(&alias,"user.language.format","de");
  assert_eq!(defaults.generic().language(),units("en"));
  // Reading a fresh property candidate cannot replace the captured generic owner.
  assert_eq!(alias.generic_locale().unwrap().language(),units("tr"));
  assert!(defaults.category_if_initialized(Category::Format).is_none());
  assert!(defaults.category_if_initialized(Category::Display).is_none());
  let source=source();
  let timezone=JavaDateTimezoneDefaults::new(source.clone());
  let first=JavaDateEnvironment::new_with_shared_defaults(defaults.clone(),source.clone(),timezone.clone());
  let second=JavaDateEnvironment::new_with_shared_defaults(alias.locale_defaults().unwrap(),source.clone(),timezone);
  assert!(Arc::ptr_eq(&first.locale_defaults(),&second.locale_defaults()));
  // Timezone-only use does not capture FORMAT or DISPLAY.
  assert_eq!(first.current_default_timezone().unwrap().id(),"US/Eastern");
  assert!(defaults.category_if_initialized(Category::Format).is_none());
  assert_eq!(source.format_reads.load(Ordering::SeqCst),0);
  first.set_locale_category(Some(Category::Format),Some(Locale::FRANCE)).unwrap();
  assert!(second.format_locale_snapshot().unwrap().java_identity_eq(&Locale::FRANCE));
  defaults.set_category(Some(Category::Display),Some(Locale::GERMAN)).unwrap();
  assert!(second.generic_locale_snapshot().java_identity_eq(&first.generic_locale_snapshot()));
  let before=first.capture_format_defaults().unwrap();
  second.set_generic_locale(Some(Locale::JAPAN)).unwrap();
  assert!(first.generic_locale_snapshot().java_identity_eq(&Locale::JAPAN));
  assert!(before.locale.java_identity_eq(&Locale::FRANCE));
  assert!(defaults.category_if_initialized(Category::Display).unwrap().java_identity_eq(&Locale::JAPAN));
  drop(properties);drop(alias);drop(defaults);drop(first);
  assert!(second.format_locale_snapshot().unwrap().java_identity_eq(&Locale::JAPAN));
  assert_eq!(source.format_reads.load(Ordering::SeqCst),0);
 }

 #[test] fn process_initialization_failures_and_iso_policy_are_retained_across_clones(){
  use super::java_process_locale::{JavaProcessProperties,JavaProcessBootError};
  let failed=JavaProcessProperties::<Header>::new();
  put(&failed,"user.extensions","u_ca_gregory");
  assert!(matches!(failed.locale_defaults(),Err(JavaProcessBootError::UnsupportedExtensions)));
  failed.clear(&units("user.extensions"));
  assert!(matches!(failed.clone().locale_defaults(),Err(JavaProcessBootError::UnsupportedExtensions)));
  let properties=JavaProcessProperties::<Header>::new();
  put(&properties,"user.language","he");put(&properties,"java.locale.useOldISOCodes","true");
  let defaults=properties.locale_defaults().unwrap();
  assert_eq!(defaults.generic().language(),units("iw"));
  put(&properties,"java.locale.useOldISOCodes","false");
  put(&properties,"user.language.format","id");
  assert_eq!(properties.clone().category_locale(Category::Format,&defaults.generic()).unwrap().language(),units("in"));
 }

 #[test] fn independent_boot_sources_from_cloned_properties_reuse_the_process_defaults(){
  use super::java_date_boot::*;
  struct Discovery;
  impl JavaDateNativeDiscovery for Discovery {
   fn locale_inputs(&self)->Result<JavaDateNativeLocales,JavaDateBootError>{
    Ok(JavaDateNativeLocales {display:JavaDateNativeLocaleParts::default(),format:JavaDateNativeLocaleParts::default()})
   }
   fn timezone_id(&self)->Result<String,JavaDateBootError>{Ok("UTC".into())}
   fn gmt_offset_fallback(&self)->Result<(String,i32),JavaDateBootError>{panic!("unexpected fallback")}
  }
  let properties=JavaDatePropertyStore::<Header>::new();
  put(&properties,"user.language","en");
  let first=JavaDateBootSource::new(properties.clone(),Arc::new(Discovery)).initialize_environment().unwrap();
  put(&properties,"user.language","tr");
  let second=JavaDateBootSource::new(properties,Arc::new(Discovery)).initialize_environment().unwrap();
  assert!(Arc::ptr_eq(&first.locale_defaults(),&second.locale_defaults()));
  first.set_generic_locale(Some(Locale::FRANCE)).unwrap();
  assert!(second.generic_locale_snapshot().java_identity_eq(&Locale::FRANCE));
 }

 #[test] fn lazy_format_snapshot_keeps_owners_and_current_zone_remains_live(){
  let source=source();let env=JavaDateEnvironment::new(Locale::US,source.clone());
  assert_eq!(source.format_reads.load(Ordering::SeqCst),0);
  assert!(env.initialized_locale_category(Category::Display).is_none());
  assert!(env.initialized_locale_category(Category::Format).is_none());
  let old=env.capture_format_defaults().unwrap();
  assert!(old.locale.java_identity_eq(&source.format));assert_eq!(old.timezone.id(),"US/Eastern");
  assert!(env.generic_locale_snapshot().java_identity_eq(&Locale::US));
  assert!(env.initialized_locale_category(Category::Display).is_none());
  assert_eq!(source.format_reads.load(Ordering::SeqCst),1);
  env.set_locale_category(Some(Category::Format),Some(Locale::JAPAN)).unwrap();
  env.set_timezone_selection(JavaDateZoneSelection::exact_id("Asia/Shanghai").unwrap());
  let changed=env.capture_format_defaults().unwrap();
  assert!(changed.locale.java_identity_eq(&Locale::JAPAN));
  assert_eq!(changed.timezone.id(),"Asia/Shanghai");
  assert!(old.locale.java_identity_eq(&source.format));assert_eq!(old.timezone.id(),"US/Eastern");
  assert_eq!(env.current_default_timezone().unwrap().id(),"Asia/Shanghai");
  assert_eq!(source.format_reads.load(Ordering::SeqCst),1);
  assert_eq!(source.zone_reads.load(Ordering::SeqCst),1);
  drop(env);drop(source);assert_eq!(old.locale.country(),[70,82]);
  assert_eq!(old.timezone.offsets(0,OffsetMode::Utc),ZoneOffsets{raw:-18_000_000,dst:0});
 }

 #[test] fn zone_clear_reloads_properties_and_fixed_offsets_are_not_utc_fallbacks(){
  let source=source();let env=JavaDateEnvironment::new(Locale::US,source.clone());
  assert_eq!(env.current_default_timezone().unwrap().id(),"US/Eastern");
  *source.zone.lock().unwrap()=JavaDateZoneSelection::from_resolved_fixed_offset(
   "GMT+05:30".into(),19_800_000);
  assert_eq!(env.current_default_timezone().unwrap().id(),"US/Eastern");
  env.clear_timezone_selection();let fixed=env.current_default_timezone().unwrap();
  assert_eq!(fixed.id(),"GMT+05:30");
  for mode in [OffsetMode::Utc,OffsetMode::Standard,OffsetMode::Wall]{
   assert_eq!(fixed.offsets(0,mode),ZoneOffsets{raw:19_800_000,dst:0});
  }
  assert_eq!(source.zone_reads.load(Ordering::SeqCst),2);
  assert!(matches!(JavaDateZoneSelection::exact_id("NoSuch/Zone"),
   Err(JavaDateConfigurationError::UnknownLegacyZone(_))));
  assert_eq!(env.set_locale_category(None,None),Err(NullDefault::Category));
  assert_eq!(env.set_generic_locale(None),Err(NullDefault::Locale));
 }

 struct Reentrant { environment:Mutex<Weak<JavaDateEnvironment>> }
 impl JavaDatePropertySource for Reentrant {
  fn format_locale_candidate(&self,_:&Locale)->Result<Locale,JavaDateConfigurationError>{
   let env=self.environment.lock().unwrap().upgrade().unwrap();
   env.set_locale_category(Some(Category::Format),Some(Locale::FRANCE)).unwrap();
   Ok(Locale::GERMAN)
  }
  fn timezone_candidate(&self)->Result<JavaDateZoneSelection,JavaDateConfigurationError>{
   let env=self.environment.lock().unwrap().upgrade().unwrap();
   env.set_timezone_selection(JavaDateZoneSelection::exact_id("Cuba").unwrap());
   Ok(JavaDateZoneSelection::exact_id("UTC").unwrap())
  }
 }
 #[test] fn reentrant_setters_win_without_locks_spanning_property_callbacks(){
  let source=Arc::new(Reentrant{environment:Mutex::new(Weak::new())});
  let env=Arc::new(JavaDateEnvironment::new(Locale::US,source.clone()));
  *source.environment.lock().unwrap()=Arc::downgrade(&env);
  let snapshot=env.capture_format_defaults().unwrap();
  assert!(snapshot.locale.java_identity_eq(&Locale::FRANCE));
  assert_eq!(snapshot.timezone.id(),"Cuba");
  env.set_generic_locale(Some(Locale::JAPAN)).unwrap();
  assert!(env.format_locale_snapshot().unwrap().java_identity_eq(&Locale::JAPAN));
  assert!(env.initialized_locale_category(Category::Display).unwrap().java_identity_eq(&Locale::JAPAN));
 }

 struct ResetDuringRead { environment:Mutex<Weak<JavaDateEnvironment>>, reads:AtomicUsize, fail_first:bool }
 impl JavaDatePropertySource for ResetDuringRead {
  fn format_locale_candidate(&self,_:&Locale)->Result<Locale,JavaDateConfigurationError>{Ok(Locale::US)}
  fn timezone_candidate(&self)->Result<JavaDateZoneSelection,JavaDateConfigurationError>{
   if self.reads.fetch_add(1,Ordering::SeqCst)==0 {
    let env=self.environment.lock().unwrap().upgrade().unwrap();
    env.clear_timezone_selection();
    if self.fail_first {return Err(JavaDateConfigurationError::UnsupportedProfile("obsolete property read"));}
    return JavaDateZoneSelection::exact_id("UTC");
   }
   JavaDateZoneSelection::exact_id("America/New_York")
  }
 }
 #[test] fn reset_invalidates_in_flight_candidates_and_obsolete_failures(){
  for fail_first in [false,true]{
   let source=Arc::new(ResetDuringRead{environment:Mutex::new(Weak::new()),reads:AtomicUsize::new(0),fail_first});
   let env=Arc::new(JavaDateEnvironment::new(Locale::US,source.clone()));
   *source.environment.lock().unwrap()=Arc::downgrade(&env);
   assert_eq!(env.current_default_timezone().unwrap().id(),"America/New_York");
   assert_eq!(source.reads.load(Ordering::SeqCst),2);
   assert_eq!(env.current_default_timezone().unwrap().id(),"America/New_York");
   assert_eq!(source.reads.load(Ordering::SeqCst),2);
  }
 }
}
"#,
    }], "2024", &[], 7);
}
