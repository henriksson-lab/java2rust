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
    let properties = java_process_locale::JavaProcessProperties::new();
    for (key, value) in initial {
        properties.set(key, value);
    }
    let installation = JavaNativeProcessInstallation {
        process: java_native_process::JavaNativeProcess::new(properties),
    };
    JAVA_NATIVE_PROCESS_INSTALLATION
        .set(installation)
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
