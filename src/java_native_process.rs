// java2rust-runtime-bundle: java-text-case
// Internal declared launch state; this is not a public System/Locale facade.
use super::java_process_locale::{JavaProcessBootError, JavaProcessProperties, JavaProcessText};
use java_text_case_runtime::locale_defaults::LocaleDefaults;
use std::sync::{Arc, OnceLock};

#[derive(Clone)]
pub struct JavaNativeProcessBootstrap {
    pub locales: Arc<LocaleDefaults>,
    pub allow_ambiguous_ip_literals: bool,
}

/// One declared native process. Initial properties are supplied by its trusted
/// launcher as a complete selected startup configuration; arbitrary sparse-map
/// misses grant no authority to implement public System property operations.
pub struct JavaNativeProcess<T: JavaProcessText> {
    properties: JavaProcessProperties<T>,
    builtin_url_security: Option<JavaProcessProperties<T>>,
    bootstrap: OnceLock<Result<JavaNativeProcessBootstrap, JavaProcessBootError>>,
}
impl<T: JavaProcessText> JavaNativeProcess<T> {
    pub fn new(properties: JavaProcessProperties<T>) -> Self {
        Self {
            properties,
            builtin_url_security: None,
            bootstrap: OnceLock::new(),
        }
    }
    /// Explicit default-handler/no-Java-resolver-SPI/no-SecurityManager world.
    /// The supplied Security catalogue is independent of System properties.
    pub fn with_builtin_url_security(
        properties: JavaProcessProperties<T>,
        security: JavaProcessProperties<T>,
    ) -> Self {
        Self {
            properties,
            builtin_url_security: Some(security),
            bootstrap: OnceLock::new(),
        }
    }
    pub fn builtin_url_security(&self) -> Option<JavaProcessProperties<T>> {
        self.builtin_url_security.clone()
    }
    pub fn properties(&self) -> JavaProcessProperties<T> {
        self.properties.clone()
    }
    pub fn bootstrap(&self) -> Result<&JavaNativeProcessBootstrap, JavaProcessBootError> {
        self.bootstrap
            .get_or_init(|| {
                // SystemProps native locale fills precede Java class initialization.
                let native = super::java_process_locale_linux::native_locale_inputs()?;
                self.properties.initialize_native_properties(&native);
                let key = "jdk.net.allowAmbiguousIPAddressLiterals"
                    .encode_utf16()
                    .collect::<Vec<_>>();
                // For the word TRUE each pinned Java simple-case equivalence class
                // consists only of its ASCII upper/lower pair. This is not a general
                // String.equalsIgnoreCase implementation or Locale-dependent casing.
                let allow_ambiguous_ip_literals = self.properties.get(&key).is_some_and(|value| {
                    let units = value.units();
                    units.len() == 4
                        && units
                            .iter()
                            .zip(b"true")
                            .all(|(&u, &ascii)| u == u16::from(ascii) || u == u16::from(ascii - 32))
                });
                let locales = self.properties.locale_defaults()?;
                Ok(JavaNativeProcessBootstrap {
                    locales,
                    allow_ambiguous_ip_literals,
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }
}
