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
}
static JAVA_NATIVE_PROCESS_INSTALLATION: std::sync::OnceLock<JavaNativeProcessInstallation> =
    std::sync::OnceLock::new();

/// Native startup configuration only. The caller declares these selected Java
/// property values/absences; this does not infer -D properties from OS variables.
/// Native locale fills run at bootstrap, outside SOURCE class initialization.
pub fn java_native_process_install_classpath_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    java_native_process_install_selected_properties(initial, None)
}
/// Declares one builtin URL handler/resolver deployment with no Java SPI,
/// custom factory or SecurityManager. Both selected property catalogues are
/// complete declarations, including absence, rather than environment guesses.
pub fn java_native_process_install_classpath_builtin_url_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
    security: Vec<(Vec<u16>, JavaString)>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    java_native_process_install_selected_properties(initial, Some(security))
}
fn java_native_process_install_selected_properties(
    initial: Vec<(Vec<u16>, JavaString)>,
    security: Option<Vec<(Vec<u16>, JavaString)>>,
) -> Result<(), java_process_locale::JavaProcessBootError> {
    let properties = java_process_locale::JavaProcessProperties::new();
    for (key, value) in initial {
        properties.set(key, value);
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
        .set(JavaNativeProcessInstallation { process })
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
