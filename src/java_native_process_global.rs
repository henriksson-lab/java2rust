// Actual managed-header installation for one generated native library. The
// launcher installs initial properties before any supported SOURCE entry.
impl java_process_locale::JavaProcessText for JavaString {
    fn units(&self) -> &[u16] {
        self.units()
    }
    fn from_units(units: Vec<u16>) -> Self {
        JavaString::from_units(units)
    }
}
pub struct JavaNativeProcessInstallation {
    process: java_native_process::JavaNativeProcess<JavaString>,
    // Public read authority is separate from internal Locale/Date defaults.
    // true denotes an explicitly provided value, false an explicit absence.
    public_read_domain: std::collections::BTreeMap<Vec<u16>, bool>,
}
static JAVA_NATIVE_PROCESS_INSTALLATION: std::sync::OnceLock<JavaNativeProcessInstallation> =
    std::sync::OnceLock::new();

/// Native startup configuration only. The caller declares these selected Java
/// property values/absences; this does not infer -D properties from OS variables.
/// Native locale fills run at bootstrap, outside SOURCE class initialization.
pub fn java_native_process_install_classpath_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    java_native_process_install_selected_properties(initial, None, Vec::new())
}
/// Declare public read authority without guessing absence from a sparse map.
/// Provided entries retain their original headers in the same process store.
pub fn java_native_process_install_classpath_properties_with_absent(
    initial: Vec<(Vec<u16>, JavaString)>, absent: Vec<Vec<u16>>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    java_native_process_install_selected_properties(initial, None, absent)
}
/// Declares one builtin URL handler/resolver deployment with no Java SPI,
/// custom factory or SecurityManager. Both selected property catalogues are
/// complete declarations, including absence, rather than environment guesses.
pub fn java_native_process_install_classpath_builtin_url_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
    security: Vec<(Vec<u16>, JavaString)>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    java_native_process_install_selected_properties(initial, Some(security), Vec::new())
}
fn java_native_process_install_selected_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
    security: Option<Vec<(Vec<u16>, JavaString)>>,
    absent: Vec<Vec<u16>>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    let properties = java_process_locale::JavaProcessProperties::new();
    let mut public_read_domain = std::collections::BTreeMap::new();
    for (key, value) in initial {
        public_read_domain.insert(key.clone(), true);
        properties.set(key, value);
    }
    for key in absent {
        if public_read_domain.insert(key, false).is_some() {
            return Err(java_process_locale::JavaProcessBootError::NativeDiscovery(
                "conflicting public property declarations",
            ));
        }
    }
    let process = if let Some(entries) = security {
        let security = java_process_locale::JavaProcessProperties::new();
        for (key, value) in entries {
            security.set(key, value);
        }
        java_native_process::JavaNativeProcess::with_builtin_url_security(properties, security)
    } else {
        java_native_process::JavaNativeProcess::new(properties)
    };
    JAVA_NATIVE_PROCESS_INSTALLATION
        .set(JavaNativeProcessInstallation { process, public_read_domain })
        .map_err(|_| {
            java_process_locale::JavaProcessBootError::NativeDiscovery(
                "native launch already configured",
            )
        })
}

pub fn java_native_process_bootstrap_result() -> Result<
    &'static java_native_process::JavaNativeProcessBootstrap,
    java_process_locale::JavaProcessBootError,
> {
    JAVA_NATIVE_PROCESS_INSTALLATION
        .get()
        .ok_or(java_process_locale::JavaProcessBootError::NativeDiscovery(
            "native launch configuration required before SOURCE entry",
        ))?
        .process
        .bootstrap()
}
pub fn java_native_process_bootstrap() {
    java_native_process_bootstrap_result()
        .unwrap_or_else(|error| panic!("unsupported native process configuration: {error:?}"));
}
fn java_native_process_properties_if_configured()
-> Option<java_process_locale::JavaProcessProperties<JavaString>> {
    JAVA_NATIVE_PROCESS_INSTALLATION.get().map(|installation| {
        java_native_process_bootstrap();
        installation.process.properties()
    })
}

/// Date and the Locale consumers share the startup property and default owners.
fn java_native_locale_properties() -> Result<
    java_process_locale::JavaProcessProperties<JavaString>,
    java_process_locale::JavaProcessBootError,
> {
    use java_process_locale::{JavaProcessBootError, JavaProcessProperties};

    static FALLBACK: std::sync::OnceLock<
        Result<JavaProcessProperties<JavaString>, JavaProcessBootError>,
    > = std::sync::OnceLock::new();
    if let Some(properties) = java_native_process_properties_if_configured() {
        return Ok(properties);
    }
    FALLBACK
        .get_or_init(|| {
            let properties = JavaProcessProperties::new();
            properties.initialize_native_properties(
                &java_process_locale_linux::native_locale_inputs()?,
            );
            Ok(properties)
        })
        .clone()
}

fn java_native_system_property_read(key: Option<JavaString>) -> Result<Option<JavaString>, JavaException> {
    let key = key.ok_or_else(|| JavaException::new("NullPointerException", "key can't be null"))?;
    if key.units().is_empty() {
        return Err(JavaException::new("IllegalArgumentException", "key can't be empty"));
    }
    let installation = JAVA_NATIVE_PROCESS_INSTALLATION.get()
        .expect("unsupported public System property read: native launch configuration required");
    java_native_process_bootstrap();
    match installation.public_read_domain.get(key.units()) {
        Some(true) => Ok(Some(installation.process.properties().get(key.units())
            .expect("unsupported public System property read: provided header is missing"))),
        Some(false) => {
            if installation.process.properties().get(key.units()).is_some() {
                panic!("unsupported public System property read: declared absence conflicts with native bootstrap");
            }
            Ok(None)
        },
        None => panic!("unsupported public System property read: no declared property input authority"),
    }
}

pub fn java_native_system_get_property(key: Option<JavaString>) -> Result<Option<JavaString>, JavaException> {
    java_native_system_property_read(key)
}
pub fn java_native_system_get_property_or_default(
    key: Option<JavaString>, default_value: Option<JavaString>,
) -> Result<Option<JavaString>, JavaException> {
    // Both owned inputs have already completed before entering this kernel.
    Ok(java_native_system_property_read(key)?.or(default_value))
}

/// Native epoch wall-clock milliseconds, shared by System and Date. This reads
/// the clock only: no Date, URL, locale or process initialization is performed.
pub fn java_native_process_current_time_millis() -> i64 {
    java_native_process_clock_millis_at(std::time::SystemTime::now())
}
fn java_native_process_clock_millis_at(now: std::time::SystemTime) -> i64 {
    match now.duration_since(std::time::UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as i64,
        Err(error) => {
            let duration=error.duration();
            // Java epoch milliseconds floor negative fractional milliseconds.
            // SystemTimeError supplies an absolute positive duration, so ceil
            // its millisecond magnitude before applying the negative sign.
            let fraction=i64::from(duration.subsec_nanos()%1_000_000!=0);
            (duration.as_millis() as i64).wrapping_add(fraction).wrapping_neg()
        }
    }
}
