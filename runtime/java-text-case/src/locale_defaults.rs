//! Retained Locale default-state kernel. Startup/property decoding is supplied
//! by the embedding Java runtime; this module never reads process environment.
use crate::locale::Locale;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Display,
    Format,
}
impl Category {
    fn index(self) -> usize {
        match self {
            Self::Display => 0,
            Self::Format => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NullDefault {
    Category,
    Locale,
}
impl NullDefault {
    pub fn setter_message(self) -> &'static str {
        match self {
            Self::Category => "Category cannot be NULL",
            Self::Locale => "Can't set default locale to NULL",
        }
    }
}

struct State {
    generic: Locale,
    categories: [Option<Locale>; 2],
}

/// Owns default references, not copies of their metadata. Each operation drops
/// its guard before returning. Property reads and user code must run outside
/// this state lock. The caller performs any platform permission checks first.
pub struct LocaleDefaults {
    state: Mutex<State>,
}
impl LocaleDefaults {
    /// JDK category defaults are lazy. Supplying the initial generic locale
    /// does not eagerly consult or initialize DISPLAY or FORMAT properties.
    pub fn new(initial: Locale) -> Self {
        Self {
            state: Mutex::new(State {
                generic: initial,
                categories: [None, None],
            }),
        }
    }
    pub fn generic(&self) -> Locale {
        self.state.lock().unwrap().generic.clone()
    }
    pub fn category_if_initialized(&self, category: Category) -> Option<Locale> {
        self.state.lock().unwrap().categories[category.index()].clone()
    }
    /// Install a candidate computed from the real Java property snapshot only
    /// if no setter/initializer has already supplied the category. A racing
    /// setter wins; a stale computed candidate never overwrites its header.
    pub fn initialize_category_if_unset(&self, category: Category, candidate: Locale) -> Locale {
        self.state.lock().unwrap().categories[category.index()]
            .get_or_insert(candidate)
            .clone()
    }
    pub fn category_with<E>(
        &self,
        category: Category,
        resolve: impl FnOnce(&Locale) -> Result<Locale, E>,
    ) -> Result<Locale, E> {
        if let Some(locale) = self.category_if_initialized(category) {
            return Ok(locale);
        }
        let candidate = resolve(&self.generic());
        // Honor an installed value even when computing a candidate failed.
        if let Some(locale) = self.category_if_initialized(category) {
            return Ok(locale);
        }
        Ok(self.initialize_category_if_unset(category, candidate?))
    }

    pub fn set_generic(&self, locale: Option<Locale>) -> Result<(), NullDefault> {
        let locale = locale.ok_or(NullDefault::Locale)?;
        let mut state = self.state.lock().unwrap();
        state.categories = [Some(locale.clone()), Some(locale.clone())];
        state.generic = locale;
        Ok(())
    }
    pub fn set_category(
        &self,
        category: Option<Category>,
        locale: Option<Locale>,
    ) -> Result<(), NullDefault> {
        let category = category.ok_or(NullDefault::Category)?;
        let locale = locale.ok_or(NullDefault::Locale)?;
        self.state.lock().unwrap().categories[category.index()] = Some(locale);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lazy_defaults_keep_setter_headers_and_outlive_caller_and_state() {
        let defaults = LocaleDefaults::new(Locale::US);
        assert!(
            defaults
                .category_if_initialized(Category::Display)
                .is_none()
        );
        assert!(defaults.category_if_initialized(Category::Format).is_none());
        let retained = Locale::from_legacy_parts(&[116, 114], &[], &[], false);
        defaults.set_generic(Some(retained.clone())).unwrap();
        assert!(defaults.generic().java_identity_eq(&retained));
        assert!(
            defaults
                .initialize_category_if_unset(Category::Display, Locale::GERMAN)
                .java_identity_eq(&retained)
        );
        defaults
            .set_category(Some(Category::Display), Some(Locale::GERMAN))
            .unwrap();
        assert!(defaults.generic().java_identity_eq(&retained));
        assert!(
            defaults
                .category_if_initialized(Category::Format)
                .unwrap()
                .java_identity_eq(&retained)
        );
        assert_eq!(defaults.set_generic(None), Err(NullDefault::Locale));
        assert_eq!(
            defaults.set_category(None, None),
            Err(NullDefault::Category)
        );
        let escaped = defaults.generic();
        drop(retained);
        drop(defaults);
        assert_eq!(escaped.language(), [116, 114]);
    }
    #[test]
    fn lazy_category_lookup_honors_a_reentrant_setter_and_skips_later_resolution() {
        let defaults = LocaleDefaults::new(Locale::US);
        let selected = defaults
            .category_with(Category::Format, |generic| {
                assert!(generic.java_identity_eq(&Locale::US));
                defaults
                    .set_category(Some(Category::Format), Some(Locale::GERMAN))
                    .unwrap();
                Err("invalid property")
            })
            .unwrap();
        assert!(selected.java_identity_eq(&Locale::GERMAN));
        let selected = defaults
            .category_with::<()>(Category::Format, |_| {
                panic!("FORMAT is already initialized")
            })
            .unwrap();
        assert!(selected.java_identity_eq(&Locale::GERMAN));
        assert!(
            defaults
                .category_if_initialized(Category::Display)
                .is_none()
        );
    }

    #[test]
    fn property_computation_runs_without_guards_and_racing_setter_wins() {
        let defaults = std::sync::Arc::new(LocaleDefaults::new(Locale::US));
        assert!(
            defaults
                .category_if_initialized(Category::Display)
                .is_none()
        );
        let for_setter = defaults.clone();
        std::thread::spawn(move || {
            for_setter
                .set_category(Some(Category::Display), Some(Locale::GERMAN))
                .unwrap()
        })
        .join()
        .unwrap();
        assert!(
            defaults
                .initialize_category_if_unset(Category::Display, Locale::FRENCH)
                .java_identity_eq(&Locale::GERMAN)
        );
        // Returned snapshots retain immutable headers and permit immediate
        // mutation/reentry; no internal guard escapes through the value.
        let escaped = defaults.generic();
        defaults.set_generic(Some(Locale::JAPANESE)).unwrap();
        assert!(escaped.java_identity_eq(&Locale::US));
        assert!(defaults.generic().java_identity_eq(&Locale::JAPANESE));
    }
}
