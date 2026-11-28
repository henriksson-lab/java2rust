//! Native address service for URL Object operations. A deployment supplies its
//! proved provider/permission/startup policy; arbitrary later Java SPI code is
//! never executed and missing native capability is never a negative DNS result.
mod cache;
#[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
mod linux;
mod scanner;
use crate::{Address, IpLiteralPolicy, Resolution, Text, hex_digit};
pub use cache::NameCache;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolverError {
    UnsupportedNativeTarget,
    NativeConfiguration(&'static str),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookupFailure {
    UnknownHost,
    Capability(ResolverError),
}
pub trait NameBackend {
    fn lookup(&self, host: &[u16]) -> Result<Vec<Address>, LookupFailure>;
}
pub trait CachePolicy {
    fn now_nanos(&self) -> i64;
    fn ttl_seconds(&self, success: bool) -> Result<i32, ResolverError>;
}
/// Values come from an authenticated startup/security-property snapshot. This
/// constructor does not guess a Java installation's security configuration.
pub struct TimedCachePolicy {
    origin: std::time::Instant,
    positive: i32,
    negative: i32,
}
impl TimedCachePolicy {
    pub fn new(positive_seconds: i32, negative_seconds: i32) -> Self {
        Self {
            origin: std::time::Instant::now(),
            positive: positive_seconds.max(-1),
            negative: negative_seconds.max(-1),
        }
    }
}
impl CachePolicy for TimedCachePolicy {
    fn now_nanos(&self) -> i64 {
        self.origin.elapsed().as_nanos() as i64
    }
    fn ttl_seconds(&self, positive: bool) -> Result<i32, ResolverError> {
        Ok(if positive {
            self.positive
        } else {
            self.negative
        })
    }
}
/// Joint policy capture at first completed hostname lookup. The clock never
/// reads configuration. The supplied reader is trusted native configuration,
/// not a Java callback: it must not reenter this initialization cell.
///
/// Both successful configuration and capability failures are retained once.
/// A retained capability failure remains an error; it is never TTL zero or a
/// negative hostname observation. Mutating properties cannot restart this cell.
pub struct DeferredCachePolicy<F> {
    origin: std::time::Instant,
    reader: F,
    values: std::sync::OnceLock<Result<(i32, i32), ResolverError>>,
}
impl<F> DeferredCachePolicy<F> {
    pub fn new(reader: F) -> Self {
        Self {
            origin: std::time::Instant::now(),
            reader,
            values: std::sync::OnceLock::new(),
        }
    }
}
impl<F: Fn() -> Result<(i32, i32), ResolverError>> CachePolicy for DeferredCachePolicy<F> {
    fn now_nanos(&self) -> i64 {
        self.origin.elapsed().as_nanos() as i64
    }
    fn ttl_seconds(&self, positive: bool) -> Result<i32, ResolverError> {
        self.values
            .get_or_init(|| {
                (self.reader)().map(|(positive, negative)| (positive.max(-1), negative.max(-1)))
            })
            .as_ref()
            .map(|&(p, n)| if positive { p } else { n })
            .map_err(Clone::clone)
    }
}
/// Pinned InetAddressCachePolicy property precedence for an explicitly declared
/// default-provider world without a Java SecurityManager. Readers supply proved
/// property presence/absence, not guessed environment values. Security values
/// use trimmed decimal parseInt; System fallbacks use untrimmed Integer.decode.
/// Missing or invalid values select the original no-SecurityManager defaults.
/// Missing native property capability remains an error rather than a default.
pub fn closed_cache_ttls_from_properties(
    mut security: impl FnMut(&str) -> Result<Option<Vec<u16>>, ResolverError>,
    mut system: impl FnMut(&str) -> Result<Option<Vec<u16>>, ResolverError>,
) -> Result<(i32, i32), ResolverError> {
    let mut read = |security_key, system_key, default| -> Result<i32, ResolverError> {
        let primary = security(security_key)?.and_then(|value| {
            let mut value = value.as_slice();
            while value.first().is_some_and(|&unit| unit <= 0x20) {
                value = &value[1..];
            }
            while value.last().is_some_and(|&unit| unit <= 0x20) {
                value = &value[..value.len() - 1];
            }
            cache_property_integer(value, false)
        });
        let value = match primary {
            Some(value) => value,
            None => system(system_key)?
                .and_then(|value| cache_property_integer(&value, true))
                .unwrap_or(default),
        };
        Ok(value.max(-1))
    };
    let positive = read("networkaddress.cache.ttl", "sun.net.inetaddr.ttl", 30)?;
    let negative = read(
        "networkaddress.cache.negative.ttl",
        "sun.net.inetaddr.negative.ttl",
        0,
    )?;
    Ok((positive, negative))
}

/// Integer.parseInt/Integer.decode's selected radix and signed i32 range. Java
/// parses UTF16 char units with Character.digit; ASCII-only Rust parsers would
/// reject valid Arabic/fullwidth digits. Prefixes and signs remain ASCII-only.
fn cache_property_integer(value: &[u16], decode: bool) -> Option<i32> {
    let first = *value.first()?;
    let negative = first == u16::from(b'-');
    let mut index = usize::from(negative || first == u16::from(b'+'));
    let mut radix = 10u32;
    if decode {
        if value.get(index) == Some(&u16::from(b'0'))
            && matches!(value.get(index + 1), Some(0x78 | 0x58))
        {
            index += 2;
            radix = 16;
        } else if value.get(index) == Some(&u16::from(b'#')) {
            index += 1;
            radix = 16;
        } else if value.get(index) == Some(&u16::from(b'0')) && value.len() > index + 1 {
            index += 1;
            radix = 8;
        }
    }
    let digits = value.get(index..).filter(|digits| !digits.is_empty())?;
    let limit = if negative {
        2_147_483_648u32
    } else {
        2_147_483_647u32
    };
    let mut parsed = 0u32;
    for &unit in digits {
        let digit = u32::from(crate::hex_digit(unit, IpLiteralPolicy::JavaCharacter)?);
        if digit >= radix {
            return None;
        }
        parsed = parsed.checked_mul(radix)?.checked_add(digit)?;
        if parsed > limit {
            return None;
        }
    }
    if negative {
        Some((-(i64::from(parsed))) as i32)
    } else {
        Some(parsed as i32)
    }
}

pub trait HostAccess {
    fn permitted(&self, host: &[u16]) -> Result<bool, ResolverError>;
}
/// Explicit witness that this native deployment has no Java SecurityManager.
pub struct NoSecurityManager;
impl HostAccess for NoSecurityManager {
    fn permitted(&self, _: &[u16]) -> Result<bool, ResolverError> {
        Ok(true)
    }
}
pub trait ScopeLookup {
    fn valid_interface_scope(
        &self,
        address: &[u8; 16],
        name: &[u16],
    ) -> Result<bool, ResolverError>;
}
pub trait HostText {
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressOrder {
    V4First,
    V6First,
    System,
}
#[derive(Clone, Copy, Debug)]
pub struct LookupPolicy {
    ipv4: bool,
    ipv6: bool,
    order: AddressOrder,
}
impl LookupPolicy {
    pub fn new(ipv4: bool, ipv6: bool, order: AddressOrder) -> Result<Self, ResolverError> {
        if !ipv4 && !ipv6 {
            return Err(ResolverError::NativeConfiguration("no address family"));
        }
        Ok(Self { ipv4, ipv6, order })
    }
    pub fn characteristics(self) -> i32 {
        let families = i32::from(self.ipv4) | i32::from(self.ipv6) << 1;
        families
            | if self.ipv4 && self.ipv6 {
                match self.order {
                    AddressOrder::V4First => 4,
                    AddressOrder::V6First => 8,
                    AddressOrder::System => 0,
                }
            } else {
                0
            }
    }
    pub fn loopback(self) -> Address {
        if self.ipv6 && (!self.ipv4 || self.order != AddressOrder::V4First) {
            let mut bytes = [0; 16];
            bytes[15] = 1;
            Address::V6(bytes)
        } else {
            Address::V4([127, 0, 0, 1])
        }
    }
    fn order(self, mut addresses: Vec<Address>) -> Vec<Address> {
        addresses.retain(|address| match address {
            Address::V4(_) => self.ipv4,
            Address::V6(_) => self.ipv6,
        });
        match self.order {
            AddressOrder::V4First => addresses.sort_by_key(|a| matches!(a, Address::V6(_))),
            AddressOrder::V6First => addresses.sort_by_key(|a| matches!(a, Address::V4(_))),
            AddressOrder::System => {}
        }
        addresses
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumericScope {
    None,
    Number(i32),
    Interface(Text),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostRoute {
    Loopback,
    Numeric(Address, NumericScope),
    Hostname(Text),
    UnknownHost,
}
/// Routing is separate from URL syntax validation. In particular scoped mapped
/// literals parse in URL(String) but are rejected by getByName; g::1 is a name.
pub fn route_host(host: Option<&[u16]>, policy: IpLiteralPolicy) -> HostRoute {
    let Some(mut host) = host.filter(|h| !h.is_empty()) else {
        return HostRoute::Loopback;
    };
    let bracketed = host[0] == b'[' as u16;
    if bracketed {
        if host.len() <= 2 || host.last() != Some(&(b']' as u16)) {
            return HostRoute::UnknownHost;
        }
        host = &host[1..host.len() - 1];
    }
    if hex_digit(host[0], policy).is_some() || host[0] == b':' as u16 {
        if let Some(bytes) = crate::ip::numeric_v4(host, policy) {
            return if bracketed {
                HostRoute::UnknownHost
            } else {
                HostRoute::Numeric(Address::V4(bytes), NumericScope::None)
            };
        }
        if policy == IpLiteralPolicy::Ascii && crate::ip::bsd_parsable_v4(host) {
            return HostRoute::UnknownHost;
        }
        let scope = host
            .iter()
            .position(|&u| u == b'%' as u16)
            .map(|i| &host[i + 1..]);
        if let Some(address) = crate::ip::numeric_v6(host, policy) {
            let scope = scope.map_or(NumericScope::None, |scope| {
                let mut value = Some(0i32);
                for &u in scope {
                    value = value.and_then(|n| {
                        if (48..=57).contains(&u) {
                            n.checked_mul(10)?.checked_add(i32::from(u - 48))
                        } else {
                            None
                        }
                    });
                }
                value.map_or_else(
                    || NumericScope::Interface(scope.to_vec()),
                    NumericScope::Number,
                )
            });
            if matches!(address, Address::V4(_)) && scope != NumericScope::None {
                return HostRoute::UnknownHost;
            }
            return HostRoute::Numeric(address, scope);
        }
        if host.contains(&(b':' as u16)) {
            return HostRoute::UnknownHost;
        }
    }
    if bracketed {
        HostRoute::UnknownHost
    } else {
        HostRoute::Hostname(host.to_vec())
    }
}

pub struct AddressResolver<B, C, S, I> {
    names: NameCache<B, C>,
    access: S,
    interfaces: I,
    policy: LookupPolicy,
    ip: IpLiteralPolicy,
}
impl<B: NameBackend, C: CachePolicy, S: HostAccess, I: ScopeLookup> AddressResolver<B, C, S, I> {
    pub fn new(
        backend: B,
        cache: C,
        access: S,
        interfaces: I,
        policy: LookupPolicy,
        ip: IpLiteralPolicy,
    ) -> Self {
        Self {
            names: NameCache::new(backend, cache),
            access,
            interfaces,
            policy,
            ip,
        }
    }
    pub fn resolve(&self, host: Option<&[u16]>) -> Result<Resolution, ResolverError> {
        match route_host(host, self.ip) {
            HostRoute::Loopback => Ok(Resolution::Address(self.policy.loopback())),
            HostRoute::UnknownHost => Ok(Resolution::UnknownHost),
            HostRoute::Numeric(address, scope) => {
                if let (Address::V6(bytes), NumericScope::Interface(name)) = (&address, scope) {
                    if !self.interfaces.valid_interface_scope(bytes, &name)? {
                        return Ok(Resolution::UnknownHost);
                    }
                }
                Ok(Resolution::Address(address))
            }
            HostRoute::Hostname(host) => {
                if !self.access.permitted(&host)? {
                    return Ok(Resolution::SecurityDenied);
                }
                match self.names.lookup(&host) {
                    Ok(addresses) => Ok(addresses
                        .into_iter()
                        .next()
                        .map_or(Resolution::UnknownHost, Resolution::Address)),
                    Err(LookupFailure::UnknownHost) => Ok(Resolution::UnknownHost),
                    Err(LookupFailure::Capability(error)) => Err(error),
                }
            }
        }
    }
}
/// Explicit default Linux/hosts-file provider world. A configured hosts file
/// replaces the platform provider; there is no fallback to DNS on file failure.
pub struct NativeNameBackend<T> {
    pub text: T,
    pub policy: LookupPolicy,
    pub hosts_file: Option<std::path::PathBuf>,
    pub ip: IpLiteralPolicy,
}
impl<T: HostText> NameBackend for NativeNameBackend<T> {
    fn lookup(&self, host: &[u16]) -> Result<Vec<Address>, LookupFailure> {
        let result = if let Some(path) = &self.hosts_file {
            self.lookup_file(path, host)
        } else {
            platform_lookup(host, self.policy)
        };
        match result {
            Err(LookupFailure::UnknownHost)
                if self
                    .text
                    .equals_ignore_case(host, &"localhost".encode_utf16().collect::<Vec<_>>()) =>
            {
                Ok(vec![self.policy.loopback()])
            }
            other => other,
        }
    }
}
impl<T: HostText> NativeNameBackend<T> {
    fn lookup_file(
        &self,
        path: &std::path::Path,
        host: &[u16],
    ) -> Result<Vec<Address>, LookupFailure> {
        let bytes = std::fs::read(path).map_err(|_| LookupFailure::UnknownHost)?;
        let mut addresses = Vec::new();
        // Actual Scanner(File,UTF8).nextLine read/decode boundary, not lossy
        // replacement. Decoding failures close the scanner at its prior buffer.
        for line in scanner::lines(&bytes) {
            let line = &line[..line.iter().position(|&u| u == 35).unwrap_or(line.len())];
            if host.len() > line.len() || !line.windows(host.len()).any(|w| w == host) {
                continue;
            }
            let tokens = split_tokens(line);
            if tokens.len() < 2
                || !tokens[1..]
                    .iter()
                    .any(|token| self.text.equals_ignore_case(token, host))
            {
                continue;
            }
            let addr = crate::ip::numeric_v4(tokens[0], self.ip)
                .map(Address::V4)
                .or_else(|| crate::ip::numeric_v6(tokens[0], self.ip));
            if let Some(addr) = addr {
                addresses.push(addr);
            }
        }
        let addresses = self.policy.order(addresses);
        if addresses.is_empty() {
            Err(LookupFailure::UnknownHost)
        } else {
            Ok(addresses)
        }
    }
}
fn split_tokens(line: &[u16]) -> Vec<&[u16]> {
    let mut result = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < line.len() {
        if matches!(line[i], 9..=13 | 32) {
            result.push(&line[start..i]);
            while i < line.len() && matches!(line[i], 9..=13 | 32) {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    if start < line.len() {
        result.push(&line[start..]);
    }
    result
}
#[derive(Clone, Copy)]
pub struct LinuxInterfaces {
    ipv6_available: bool,
}
impl LinuxInterfaces {
    pub fn for_policy(policy: LookupPolicy) -> Self {
        Self {
            ipv6_available: policy.ipv6,
        }
    }
}
impl ScopeLookup for LinuxInterfaces {
    fn valid_interface_scope(
        &self,
        address: &[u8; 16],
        name: &[u16],
    ) -> Result<bool, ResolverError> {
        if !self.ipv6_available {
            return Ok(false);
        }
        #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
        {
            linux::interface_scope(address, name)
        }
        #[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
        {
            let _ = (address, name);
            Err(ResolverError::UnsupportedNativeTarget)
        }
    }
}
fn platform_lookup(host: &[u16], policy: LookupPolicy) -> Result<Vec<Address>, LookupFailure> {
    #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
    {
        linux::lookup(host, policy)
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
    {
        let _ = (host, policy);
        Err(LookupFailure::Capability(
            ResolverError::UnsupportedNativeTarget,
        ))
    }
}

/// Native availability is a startup snapshot, distinct from property parsing.
/// Retain one snapshot with the shared process service world; do not recapture
/// it after native interface/descriptor changes within that world.
#[derive(Clone, Copy, Debug)]
pub struct NativeNetworkSnapshot {
    pub ipv4: bool,
    pub ipv6: bool,
}
impl NativeNetworkSnapshot {
    pub fn discover_linux() -> Result<Self, ResolverError> {
        #[cfg(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64"))]
        {
            Ok(Self {
                ipv4: linux::family_available(2),
                ipv6: linux::ipv6_available(),
            })
        }
        #[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
        {
            Err(ResolverError::UnsupportedNativeTarget)
        }
    }
    pub fn lookup_policy(
        &self,
        text: &impl HostText,
        prefer_ipv4_stack: Option<&[u16]>,
        prefer_ipv6_addresses: Option<&[u16]>,
    ) -> Result<LookupPolicy, ResolverError> {
        let eq = |value: Option<&[u16]>, keyword: &str| {
            value.is_some_and(|v| {
                text.equals_ignore_case(v, &keyword.encode_utf16().collect::<Vec<_>>())
            })
        };
        // libnet boot Boolean.getBoolean suppresses IPv6 before Java selects
        // the Inet4/Inet6 implementation, including uppercase TRUE.
        if !self.ipv6 || eq(prefer_ipv4_stack, "true") {
            return LookupPolicy::new(true, false, AddressOrder::V4First);
        }
        if !self.ipv4 {
            return LookupPolicy::new(false, true, AddressOrder::V6First);
        }
        let order = if eq(prefer_ipv6_addresses, "true") {
            AddressOrder::V6First
        } else if eq(prefer_ipv6_addresses, "system") {
            AddressOrder::System
        } else {
            AddressOrder::V4First
        };
        LookupPolicy::new(true, true, order)
    }
}
