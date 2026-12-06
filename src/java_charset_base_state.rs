// Physical state for a translated SOURCE object's java.nio.charset.Charset base.
// This support requires the lossless JavaString ABI. It is not a builtin codec
// descriptor, an owning SOURCE upcast, a provider, or a factory dispatcher.
// The producer selects and checks constructor/accessor permissions separately.

type JavaLocalCharsetAliasSet = std::rc::Rc<
    std::cell::RefCell<JavaNativeCollection<Option<JavaString>>>,
>;
type JavaSyncCharsetAliasSet = std::sync::Arc<
    std::sync::Mutex<JavaSyncNativeCollection<Option<JavaString>>>,
>;

pub struct JavaLocalCharsetBaseState {
    name: JavaString,
    // None represents the private shared empty zeroAliases under ordinary
    // module access. No reflective identity for that private array is granted.
    aliases: Option<JavaReferenceArrayView>,
    alias_set: std::cell::RefCell<Option<JavaLocalCharsetAliasSet>>,
}

pub struct JavaSyncCharsetBaseState {
    name: JavaString,
    aliases: Option<JavaSyncReferenceArrayView>,
    alias_set: std::sync::Mutex<Option<JavaSyncCharsetAliasSet>>,
}

// Copy Java fields, not one shared Rust state allocation. If Java Object.clone
// copies an already populated aliasSet field, both copies retain that Set. If
// the field is still null, each object's later lazy initialization is separate.
impl Clone for JavaLocalCharsetBaseState {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            aliases: self.aliases.clone(),
            alias_set: std::cell::RefCell::new(self.alias_set.borrow().clone()),
        }
    }
}

impl Clone for JavaSyncCharsetBaseState {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            aliases: self.aliases.clone(),
            alias_set: std::sync::Mutex::new(
                self.alias_set.lock().unwrap_or_else(|poison| poison.into_inner()).clone(),
            ),
        }
    }
}

impl std::fmt::Debug for JavaLocalCharsetBaseState {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("JavaLocalCharsetBaseState")
            .field("name", &self.name)
            .field("aliases", &self.aliases)
            .field("aliases_cached", &self.alias_set.borrow().is_some())
            .finish()
    }
}

impl std::fmt::Debug for JavaSyncCharsetBaseState {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let cached = self.alias_set.lock().unwrap_or_else(|poison| poison.into_inner()).is_some();
        out.debug_struct("JavaSyncCharsetBaseState")
            .field("name", &self.name)
            .field("aliases", &self.aliases)
            .field("aliases_cached", &cached)
            .finish()
    }
}

fn java_charset_base_name_has_validation_bypass(name: Option<&JavaString>) -> bool {
    // These are reference comparisons with three original ldc String values,
    // not equal-content profile recognition. Even a null name evaluates the
    // literal operands before checkName dereferences it.
    for literal in ["ISO-8859-1", "US-ASCII", "UTF-8"] {
        let canonical = JavaString::intern_literal(literal);
        if name.is_some_and(|name| name.java_identity_eq(&canonical)) {
            return true;
        }
    }
    false
}

fn java_charset_base_validate_name(name: Option<&JavaString>) -> Result<(), JavaException> {
    let name = name.ok_or_else(|| JavaException::new(
        "NullPointerException",
        JavaString::fresh("Cannot invoke \"String.length()\" because \"s\" is null"),
    ))?;
    let units = name.units();
    if units.is_empty() || units.iter().enumerate().any(|(index, unit)| {
        !matches!(*unit, 0x41..=0x5a | 0x61..=0x7a | 0x30..=0x39)
            && !(index != 0 && matches!(*unit, 0x2d | 0x2b | 0x3a | 0x5f | 0x2e))
    }) {
        return Err(JavaException::from_illegal_charset_name(name.clone()));
    }
    Ok(())
}

fn java_charset_base_alias_at<A: JavaReferenceArrayAccess>(
    aliases: &A,
    index: i32,
) -> Option<JavaString> {
    // The producer has admitted a String[] slot and a complete original array
    // view. A broken native codec or non-String payload violates that contract;
    // it is not an original Java ClassCastException or successful null read.
    let value = aliases.get_result(index).unwrap_or_else(|_| {
        panic!("native Charset String[] projection failed its selected array contract")
    });
    value.map(|value| {
        java_erased_object_downcast_ref::<JavaString, _>(&value)
            .unwrap_or_else(|| {
                panic!("native Charset String[] projection returned a non-String header")
            })
            .clone()
    })
}

fn java_charset_base_validate<A: JavaReferenceArrayAccess>(
    name: Option<&JavaString>,
    aliases: Option<&A>,
) -> Result<(), JavaException> {
    if !java_charset_base_name_has_validation_bypass(name) {
        java_charset_base_validate_name(name)?;
        if let Some(aliases) = aliases {
            for index in 0..aliases.length() {
                java_charset_base_validate_name(java_charset_base_alias_at(aliases, index).as_ref())?;
            }
        }
    }
    Ok(())
}

fn java_charset_base_alias_snapshot<A: JavaReferenceArrayAccess>(
    aliases: Option<&A>,
) -> Vec<Option<JavaString>> {
    // Snapshot only when aliases() first requests its Set. The retained array
    // can have changed since validation, including new null/illegal entries.
    match aliases {
        Some(aliases) => (0..aliases.length())
            .map(|index| java_charset_base_alias_at(aliases, index))
            .collect(),
        None => Vec::new(),
    }
}

fn java_charset_base_alias_equals(left: &Option<JavaString>, right: &Option<JavaString>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.java_equals(right),
        (None, None) => true,
        _ => false,
    }
}

impl JavaLocalCharsetBaseState {
    pub fn new_result(
        name: Option<JavaString>,
        aliases: Option<JavaReferenceArrayView>,
    ) -> Result<Self, JavaException> {
        java_charset_base_ensure_initialized()?;
        java_charset_base_validate(name.as_ref(), aliases.as_ref())?;
        Ok(Self {
            name: name.expect("validated Charset constructor name is nonnull"),
            aliases,
            alias_set: std::cell::RefCell::new(None),
        })
    }

    pub fn name(&self) -> JavaString { self.name.clone() }
    pub fn to_string(&self) -> JavaString { self.name() }

    pub fn aliases_result(&self) -> Result<JavaLocalCharsetAliasSet, JavaException> {
        if let Some(cached) = self.alias_set.borrow().as_ref() {
            return Ok(cached.clone());
        }
        let values = java_charset_base_alias_snapshot(self.aliases.as_ref());
        let backing = std::rc::Rc::new(std::cell::RefCell::new(
            JavaNativeCollection::set(values, java_charset_base_alias_equals),
        ));
        let wrapper = std::rc::Rc::new(std::cell::RefCell::new(
            JavaNativeCollection::unmodifiable_from_local_collection(backing),
        ));
        let mut cache = self.alias_set.borrow_mut();
        Ok(cache.get_or_insert(wrapper).clone())
    }
}

impl JavaSyncCharsetBaseState {
    pub fn new_result(
        name: Option<JavaString>,
        aliases: Option<JavaSyncReferenceArrayView>,
    ) -> Result<Self, JavaException> {
        java_charset_base_ensure_initialized()?;
        java_charset_base_validate(name.as_ref(), aliases.as_ref())?;
        Ok(Self {
            name: name.expect("validated Charset constructor name is nonnull"),
            aliases,
            alias_set: std::sync::Mutex::new(None),
        })
    }

    pub fn name(&self) -> JavaString { self.name.clone() }
    pub fn to_string(&self) -> JavaString { self.name() }

    pub fn aliases_result(&self) -> Result<JavaSyncCharsetAliasSet, JavaException> {
        {
            let cache = self.alias_set.lock().unwrap_or_else(|poison| poison.into_inner());
            if let Some(cached) = cache.as_ref() { return Ok(cached.clone()); }
        }
        // No cache guard spans array access, conversion, equality or allocation.
        // Concurrent initial calls may build candidates; publish one cache and
        // return that retained Set. No Java monitor/race equivalence is granted.
        let values = java_charset_base_alias_snapshot(self.aliases.as_ref());
        let backing = std::sync::Arc::new(std::sync::Mutex::new(
            JavaSyncNativeCollection::set(values, java_charset_base_alias_equals),
        ));
        let wrapper = std::sync::Arc::new(std::sync::Mutex::new(
            JavaSyncNativeCollection::unmodifiable_from_sync_collection(backing),
        ));
        let mut cache = self.alias_set.lock().unwrap_or_else(|poison| poison.into_inner());
        Ok(cache.get_or_insert(wrapper).clone())
    }
}

// Finite native replacement for the nonempty original Charset initializer.
// Its deployment envelope is the compiled registry, not a Java classpath or
// future untranslated CharsetProvider/SPI execution. SOURCE active-use lowering
// must invoke this operation before constructor arguments and own <clinit>.
struct JavaCharsetBaseBootstrap {
    _provider_profiles: Vec<java_charset_runtime::Charset>,
    _zero_aliases: std::sync::Arc<std::sync::Mutex<Vec<Option<JavaString>>>>,
}

pub fn java_charset_base_ensure_initialized() -> Result<(), JavaException> {
    static BOOTSTRAP: std::sync::OnceLock<JavaCharsetBaseBootstrap> = std::sync::OnceLock::new();
    BOOTSTRAP.get_or_init(|| {
        // all() forces the real native profile/name registry, including its
        // data tables, before allocating the private shared empty String[].
        let provider_profiles = java_charset_runtime::all().collect();
        let zero_aliases = java_register_sync_array_class(
            std::sync::Arc::new(std::sync::Mutex::new(Vec::<Option<JavaString>>::new())),
            "[Ljava.lang.String;",
        );
        JavaCharsetBaseBootstrap {
            _provider_profiles: provider_profiles,
            _zero_aliases: zero_aliases,
        }
    });
    Ok(())
}
