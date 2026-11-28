// One actual native URL facade. No Default, value Eq/Hash or unchecked birth.
struct JavaNetURLProcessInputs {
    system: java_process_locale::JavaProcessProperties<JavaString>,
    security: java_process_locale::JavaProcessProperties<JavaString>,
    locales: std::sync::Arc<java_text_case_runtime::locale_defaults::LocaleDefaults>,
}
impl java_net_url_bridge::JavaUrlNativeProcessInputs for JavaNetURLProcessInputs {
    fn system_property(
        &self,
        key: &str,
    ) -> Result<Option<JavaString>, java_net_url_runtime::resolver::ResolverError> {
        match key {
            "java.net.preferIPv4Stack"
            | "java.net.preferIPv6Addresses"
            | "jdk.net.hosts.file"
            | "sun.net.inetaddr.ttl"
            | "sun.net.inetaddr.negative.ttl" => {
                Ok(self.system.get(&key.encode_utf16().collect::<Vec<_>>()))
            }
            _ => Err(
                java_net_url_runtime::resolver::ResolverError::NativeConfiguration(
                    "unproved URL property key",
                ),
            ),
        }
    }
    fn security_property(
        &self,
        key: &str,
    ) -> Result<Option<JavaString>, java_net_url_runtime::resolver::ResolverError> {
        match key {
            "networkaddress.cache.ttl" | "networkaddress.cache.negative.ttl" => {
                Ok(self.security.get(&key.encode_utf16().collect::<Vec<_>>()))
            }
            _ => Err(
                java_net_url_runtime::resolver::ResolverError::NativeConfiguration(
                    "unproved URL Security property key",
                ),
            ),
        }
    }
    fn generic_defaults(
        &self,
    ) -> Result<
        std::sync::Arc<java_text_case_runtime::locale_defaults::LocaleDefaults>,
        java_net_url_runtime::resolver::ResolverError,
    > {
        Ok(self.locales.clone())
    }
}
fn java_native_url_world()
-> &'static java_net_url_bridge::JavaUrlClasspathProcess<JavaNetURLProcessInputs> {
    static WORLD: std::sync::OnceLock<
        java_net_url_bridge::JavaUrlClasspathProcess<JavaNetURLProcessInputs>,
    > = std::sync::OnceLock::new();
    WORLD.get_or_init(|| {
        let boot=java_native_process_bootstrap_result().unwrap_or_else(|error|panic!("unsupported native URL bootstrap: {error:?}"));
        let installation=JAVA_NATIVE_PROCESS_INSTALLATION.get().expect("completed native process bootstrap");
        let system=installation.process.properties();
        if system.get(&"java.protocol.handler.pkgs".encode_utf16().collect::<Vec<_>>()).is_some_and(|value|!value.units().is_empty()) {
            panic!("unsupported native URL handler packages: compiled handler catalogue required");
        }
        let security=installation.process.builtin_url_security().unwrap_or_else(||
            panic!("unsupported native URL deployment: explicit builtin handler/resolver and Security property catalogue required"));
        java_net_url_bridge::JavaUrlClasspathProcess::from_captured_bootstrap(
            std::sync::Arc::new(JavaNetURLProcessInputs {system,security,locales:boot.locales.clone()}),
            if boot.allow_ambiguous_ip_literals {java_net_url_runtime::IpLiteralPolicy::JavaCharacter}
            else {java_net_url_runtime::IpLiteralPolicy::Ascii},boot.locales.clone())
    })
}
fn java_native_url_constructor_error(error: java_net_url_runtime::UrlError) -> JavaException {
    match error {
        java_net_url_runtime::UrlError::Malformed(error) => {
            let cause = error.cause().map(|cause| {
                let kind = match cause.kind() {
                    java_net_url_runtime::CauseKind::NullPointer => "NullPointerException",
                    java_net_url_runtime::CauseKind::IllegalArgument => "IllegalArgumentException",
                    java_net_url_runtime::CauseKind::NumberFormat => "NumberFormatException",
                    java_net_url_runtime::CauseKind::Runtime => "RuntimeException",
                };
                JavaException::new(kind, JavaString::from_units(cause.message().to_vec()))
            });
            JavaException::from_constructor(
                "MalformedURLException",
                Some(JavaString::from_units(error.message().to_vec())),
                cause,
            )
        }
        capability => panic!("unsupported native URL handler capability: {capability:?}"),
    }
}
fn java_native_url_object_error(
    error: java_net_url_bridge::JavaNativeUrlError<
        java_net_url_bridge::JavaUrlNativeServiceError<
            java_net_url_runtime::resolver::ResolverError,
            std::convert::Infallible,
        >,
    >,
) -> JavaException {
    match error {
        java_net_url_bridge::JavaNativeUrlError::Object(
            java_net_url_runtime::ObjectError::NullJarFile(site),
        ) => JavaException::new(
            "NullPointerException",
            JavaString::from_units(site.message()),
        ),
        java_net_url_bridge::JavaNativeUrlError::Object(
            java_net_url_runtime::ObjectError::Construction(error),
        ) => java_native_url_constructor_error(error),
        capability => panic!("unsupported native URL service capability: {capability:?}"),
    }
}
#[derive(Clone)]
pub struct JavaNetURL {
    inner: java_net_url_bridge::JavaNativeUrl<
        java_net_url_bridge::JavaUrlProcessServices<JavaNetURLProcessInputs>,
    >,
}
impl JavaNetURL {
    pub fn new_result(spec: Option<JavaString>) -> Result<Self, JavaException> {
        java_net_url_bridge::JavaNativeUrl::construct(spec, java_native_url_world().services())
            .map(|inner| Self { inner })
            .map_err(java_native_url_constructor_error)
    }
    pub fn get_class(&self) -> JavaClass<()> {
        JavaClass::literal(self.java_original_class_name())
    }
    pub fn java_original_reference(&self) -> Self {
        self.clone()
    }
    pub fn java_sync_original_reference(&self) -> Self {
        self.clone()
    }
    pub fn java_reference_identity(&self) -> *const () {
        self.inner.reference_identity()
    }
    pub fn same_reference(&self, other: &Self) -> bool {
        self.inner.same_reference(&other.inner)
    }
    pub fn java_object_equals(&self, other: Option<&Self>) -> Result<bool, JavaException> {
        self.inner
            .java_equals(other.map(|value| &value.inner))
            .map_err(java_native_url_object_error)
    }
    pub fn java_object_hash_code(&self) -> Result<i32, JavaException> {
        self.inner
            .java_hash_code()
            .map_err(java_native_url_object_error)
    }
    pub fn same_file(&self, other: Option<&Self>) -> Result<bool, JavaException> {
        let other = other.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                JavaString::from_units(
                    "Cannot invoke \"java.net.URL.getProtocol()\" because \"u2\" is null"
                        .encode_utf16()
                        .collect(),
                ),
            )
        })?;
        self.inner
            .java_same_file(&other.inner)
            .map_err(java_native_url_object_error)
    }
    pub fn get_protocol(&self) -> JavaString {
        self.inner.get_protocol()
    }
    pub fn get_host(&self) -> JavaString {
        self.inner.get_host()
    }
    pub fn get_authority(&self) -> Option<JavaString> {
        self.inner.get_authority()
    }
    pub fn get_user_info(&self) -> Option<JavaString> {
        self.inner.get_user_info()
    }
    pub fn get_path(&self) -> Option<JavaString> {
        self.inner.get_path()
    }
    pub fn get_query(&self) -> Option<JavaString> {
        self.inner.get_query()
    }
    pub fn get_ref(&self) -> Option<JavaString> {
        self.inner.get_ref()
    }
    pub fn get_file(&self) -> Option<JavaString> {
        self.inner.get_file()
    }
    pub fn get_port(&self) -> i32 {
        self.inner.get_port()
    }
    pub fn get_default_port(&self) -> i32 {
        self.inner.get_default_port()
    }
    pub fn to_external_form(&self) -> JavaString {
        self.inner.to_external_form()
    }
    pub fn java_object_to_string(&self) -> JavaString {
        self.inner.java_to_string()
    }
    pub fn java_original_class_name(&self) -> &'static str {
        "java.net.URL"
    }
    pub fn java_original_class_parents(&self) -> &'static [&'static str] {
        &["java.lang.Object", "java.io.Serializable"]
    }
}
impl std::fmt::Debug for JavaNetURL {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("JavaNetURL")
            .field(&self.inner.to_external_form().units())
            .finish()
    }
}
