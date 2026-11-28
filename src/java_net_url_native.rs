// Native URL boundary using the actual emitted JavaString carrier. This is
// compiled by the component verifier; production provider admission is pending.
// The enclosing module supplies JavaString, JavaUtf16 and the existing pinned
// java_case_insensitive_string_difference kernel. No String facade is used.
use java_net_url_runtime::{
    HandlerResolver, HandlerSelection, IpLiteralPolicy, JavaUrl, ObjectError, Resolution,
    StringField, Text, TextNode, UrlError, UrlServices,
};

/// Native resolver capability. UnknownHost/SecurityDenied are proved outcomes,
/// not substitutes for absent implementation or unavailable native configuration.
pub trait JavaUrlNativeResolver {
    type Error;
    fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error>;
}

/// Text services use the existing exact Unicode leaves. The locale callback
/// must read the shared process GENERIC default at each call, outside its lock;
/// capturing one startup/FORMAT locale would change unresolved-host hash behavior.
pub fn java_url_shared_locale_reader(
    defaults: std::sync::Arc<java_text_case_runtime::locale_defaults::LocaleDefaults>,
) -> impl Fn() -> Result<String, std::convert::Infallible> {
    move || Ok(defaults.generic().casing_language().to_string())
}

pub struct JavaUrlNativeServices<R, H, L> {
    resolver: R,
    handlers: H,
    locale_language: L,
    ip_policy: IpLiteralPolicy,
}
impl<R, H, L> JavaUrlNativeServices<R, H, L> {
    pub fn new(resolver: R, handlers: H, locale_language: L, ip_policy: IpLiteralPolicy) -> Self {
        Self {
            resolver,
            handlers,
            locale_language,
            ip_policy,
        }
    }
}
impl<R, H: HandlerResolver, L> HandlerResolver for JavaUrlNativeServices<R, H, L> {
    fn lookup(&self, protocol: &[u16]) -> HandlerSelection {
        self.handlers.lookup(protocol)
    }
}
#[derive(Debug)]
pub enum JavaUrlNativeServiceError<R, L> {
    Resolver(R),
    Locale(L),
}
impl<R, H, L, E> UrlServices for JavaUrlNativeServices<R, H, L>
where
    R: JavaUrlNativeResolver,
    H: HandlerResolver,
    L: Fn() -> Result<String, E>,
{
    type Error = JavaUrlNativeServiceError<R::Error, E>;
    fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error> {
        self.resolver
            .resolve(host)
            .map_err(JavaUrlNativeServiceError::Resolver)
    }
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> Result<bool, Self::Error> {
        Ok(left.len() == right.len()
            && java_case_insensitive_string_difference(
                &JavaUtf16::from_units(left.to_vec()),
                &JavaUtf16::from_units(right.to_vec()),
            ) == 0)
    }
    fn lowercase_default(&self, value: &[u16]) -> Result<Text, Self::Error> {
        let language = (self.locale_language)().map_err(JavaUrlNativeServiceError::Locale)?;
        Ok(java_text_case_runtime::convert(
            value,
            java_text_case_runtime::Direction::Lower,
            &language,
        )
        .into_owned())
    }
    fn ip_policy(&self) -> IpLiteralPolicy {
        self.ip_policy
    }
}

#[derive(Debug)]
pub enum JavaNativeUrlError<E> {
    Object(ObjectError<E>),
    /// Owners from unrelated declared deployment worlds must not accidentally
    /// reuse each other's cached observations. This is not a Java exception.
    DifferentServiceWorld,
}
struct JavaNativeUrlOwner<S> {
    kernel: JavaUrl,
    services: std::sync::Arc<S>,
    strings: [Option<JavaString>; 8],
}
/// All aliases retain the same kernel, service world and materialized Strings.
/// No Default or value-derived Eq/Hash is permitted for an original URL owner.
pub struct JavaNativeUrl<S>(std::sync::Arc<JavaNativeUrlOwner<S>>);
impl<S> Clone for JavaNativeUrl<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<S: UrlServices> JavaNativeUrl<S> {
    pub fn construct(
        spec: Option<JavaString>,
        services: std::sync::Arc<S>,
    ) -> Result<Self, UrlError> {
        let kernel = JavaUrl::construct(
            spec.as_ref().map(JavaString::units),
            &*services,
            services.ip_policy(),
        )?;
        let mut bindings: Vec<(TextNode, JavaString)> = Vec::new();
        let strings = FIELDS.map(|field| {
            kernel.parts().stored_text(field).map(|node| {
                if let Some((_, string)) = bindings.iter().find(|(old, _)| old.same_node(node)) {
                    return string.clone();
                }
                let string = if node.is_empty_literal() {
                    JavaString::empty_ref().clone()
                } else {
                    JavaString::from_units(node.units().to_vec())
                };
                bindings.push((node.clone(), string.clone()));
                string
            })
        });
        Ok(Self(std::sync::Arc::new(JavaNativeUrlOwner {
            kernel,
            services,
            strings,
        })))
    }
    pub fn reference_identity(&self) -> *const () {
        self.0.kernel.reference_identity()
    }
    pub fn same_reference(&self, other: &Self) -> bool {
        self.0.kernel.same_reference(&other.0.kernel)
    }
    pub fn stored_string(&self, field: StringField) -> Option<JavaString> {
        self.0.strings[field_index(field)].clone()
    }
    pub fn get_protocol(&self) -> JavaString {
        self.0.strings[0].as_ref().expect("URL protocol").clone()
    }
    pub fn get_authority(&self) -> Option<JavaString> {
        self.0.strings[1].clone()
    }
    pub fn get_user_info(&self) -> Option<JavaString> {
        self.0.strings[2].clone()
    }
    pub fn get_host(&self) -> JavaString {
        self.0.strings[3].as_ref().expect("URL host").clone()
    }
    pub fn get_path(&self) -> Option<JavaString> {
        self.0.strings[4].clone()
    }
    pub fn get_query(&self) -> Option<JavaString> {
        self.0.strings[5].clone()
    }
    pub fn get_ref(&self) -> Option<JavaString> {
        self.0.strings[6].clone()
    }
    pub fn get_file(&self) -> Option<JavaString> {
        self.0.strings[7].clone()
    }
    pub fn get_port(&self) -> i32 {
        self.0.kernel.parts().port()
    }
    pub fn get_default_port(&self) -> i32 {
        self.0.kernel.parts().default_port()
    }
    pub fn to_external_form(&self) -> JavaString {
        JavaString::from_units(self.0.kernel.parts().external_form())
    }
    pub fn java_to_string(&self) -> JavaString {
        self.to_external_form()
    }
    pub fn synchronized<T>(&self, body: impl FnOnce() -> T) -> T {
        self.0.kernel.synchronized(body)
    }
    pub fn java_equals(&self, other: Option<&Self>) -> Result<bool, JavaNativeUrlError<S::Error>> {
        let Some(other) = other else {
            return Ok(false);
        };
        self.require_same_world(other)?;
        self.0
            .kernel
            .java_equals(Some(&other.0.kernel), &*self.0.services)
            .map_err(JavaNativeUrlError::Object)
    }
    pub fn java_same_file(&self, other: &Self) -> Result<bool, JavaNativeUrlError<S::Error>> {
        self.require_same_world(other)?;
        self.0
            .kernel
            .java_same_file(&other.0.kernel, &*self.0.services)
            .map_err(JavaNativeUrlError::Object)
    }
    pub fn java_hash_code(&self) -> Result<i32, JavaNativeUrlError<S::Error>> {
        self.0
            .kernel
            .java_hash_code(&*self.0.services)
            .map_err(JavaNativeUrlError::Object)
    }
    fn require_same_world(&self, other: &Self) -> Result<(), JavaNativeUrlError<S::Error>> {
        if std::sync::Arc::ptr_eq(&self.0.services, &other.0.services) {
            Ok(())
        } else {
            Err(JavaNativeUrlError::DifferentServiceWorld)
        }
    }
}
const FIELDS: [StringField; 8] = [
    StringField::Protocol,
    StringField::Authority,
    StringField::UserInfo,
    StringField::Host,
    StringField::Path,
    StringField::Query,
    StringField::Fragment,
    StringField::File,
];
fn field_index(field: StringField) -> usize {
    match field {
        StringField::Protocol => 0,
        StringField::Authority => 1,
        StringField::UserInfo => 2,
        StringField::Host => 3,
        StringField::Path => 4,
        StringField::Query => 5,
        StringField::Fragment => 6,
        StringField::File => 7,
    }
}

#[derive(Clone, Copy)]
pub struct JavaUrlHostText;
impl java_net_url_runtime::resolver::HostText for JavaUrlHostText {
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool {
        left.len() == right.len()
            && java_case_insensitive_string_difference(
                &JavaUtf16::from_units(left.to_vec()),
                &JavaUtf16::from_units(right.to_vec()),
            ) == 0
    }
}
impl<B, C, S, I> JavaUrlNativeResolver
    for java_net_url_runtime::resolver::AddressResolver<B, C, S, I>
where
    B: java_net_url_runtime::resolver::NameBackend,
    C: java_net_url_runtime::resolver::CachePolicy,
    S: java_net_url_runtime::resolver::HostAccess,
    I: java_net_url_runtime::resolver::ScopeLookup,
{
    type Error = java_net_url_runtime::resolver::ResolverError;
    fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error> {
        self.resolve(Some(host))
    }
}

pub type JavaUrlClosedResolver = java_net_url_runtime::resolver::AddressResolver<
    java_net_url_runtime::resolver::NativeNameBackend<JavaUrlHostText>,
    java_net_url_runtime::resolver::TimedCachePolicy,
    java_net_url_runtime::resolver::NoSecurityManager,
    java_net_url_runtime::resolver::LinuxInterfaces,
>;
pub type JavaUrlClosedServices<L> =
    JavaUrlNativeServices<JavaUrlClosedResolver, java_net_url_runtime::ClosedBuiltinHandlers, L>;
/// Snapshot supplied ONCE by the actual shared process boot/property owner.
/// This factory is for a declared Linux UTF8 world with default builtin handlers,
/// no Java resolver SPI and no Java SecurityManager. The producer must prove
/// that declaration before admission; this value does not infer it from names.
pub struct JavaUrlNativeStartup {
    pub network: java_net_url_runtime::resolver::NativeNetworkSnapshot,
    pub prefer_ipv4_stack: Option<JavaString>,
    pub prefer_ipv6_addresses: Option<JavaString>,
    pub ip_policy: IpLiteralPolicy,
    pub positive_ttl_seconds: i32,
    pub negative_ttl_seconds: i32,
    pub hosts_file: Option<std::path::PathBuf>,
}
/// Bind backend, frontend, scope enumeration and URL parser to the SAME startup
/// policies. All returned URL owners must retain this one Arc service world.
pub fn java_url_closed_native_services<L>(
    startup: JavaUrlNativeStartup,
    locale_language: L,
) -> Result<std::sync::Arc<JavaUrlClosedServices<L>>, java_net_url_runtime::resolver::ResolverError>
{
    use java_net_url_runtime::resolver::*;
    let policy = startup.network.lookup_policy(
        &JavaUrlHostText,
        startup.prefer_ipv4_stack.as_ref().map(JavaString::units),
        startup
            .prefer_ipv6_addresses
            .as_ref()
            .map(JavaString::units),
    )?;
    let backend = NativeNameBackend {
        text: JavaUrlHostText,
        policy,
        hosts_file: startup.hosts_file,
        ip: startup.ip_policy,
    };
    let resolver = AddressResolver::new(
        backend,
        TimedCachePolicy::new(startup.positive_ttl_seconds, startup.negative_ttl_seconds),
        NoSecurityManager,
        LinuxInterfaces::for_policy(policy),
        policy,
        startup.ip_policy,
    );
    Ok(std::sync::Arc::new(JavaUrlNativeServices::new(
        resolver,
        java_net_url_runtime::ClosedBuiltinHandlers,
        locale_language,
        startup.ip_policy,
    )))
}
