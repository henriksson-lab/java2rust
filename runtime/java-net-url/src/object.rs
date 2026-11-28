//! Handler Object operations. Platform services are explicit native capabilities;
//! absence of an implementation must propagate as an error, never DNS failure.
use crate::*;
use std::sync::{Condvar, Mutex};

/// InetAddress value semantics. IPv6 scope identifiers and host spellings do not
/// participate in equality/hash. Numeric/hosts-file mapped literals become V4;
/// native AF_INET6 backend answers retain their actual V6 family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    V4([u8; 4]),
    V6([u8; 16]),
}
impl Address {
    pub fn java_hash(&self) -> i32 {
        match self {
            Self::V4(bytes) => i32::from_be_bytes(*bytes),
            Self::V6(bytes) => bytes.chunks_exact(4).fold(0i32, |sum, word| {
                let value = word.iter().fold(0i32, |value, &b| {
                    value.wrapping_shl(8).wrapping_add(i32::from(b as i8))
                });
                sum.wrapping_add(value)
            }),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Resolution {
    Address(Address),
    UnknownHost,
    SecurityDenied,
}

/// Services supplied by the native deployment, not Java subprocess adapters.
/// UnknownHost and SecurityDenied assert actual Java resolution outcomes;
/// unavailable or unproved resolution must return Err instead.
/// Text methods must implement Java String.equalsIgnoreCase (not full-string
/// upper/lower equality) and String.toLowerCase with the CURRENT default locale.
/// JAR operations construct temporary URLs using this same handler world/policy.
/// A completed provider must establish these capabilities before admission.
pub trait UrlServices: HandlerResolver {
    type Error;
    fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error>;
    fn equals_ignore_case(&self, left: &[u16], right: &[u16]) -> Result<bool, Self::Error>;
    fn lowercase_default(&self, value: &[u16]) -> Result<Text, Self::Error>;
    fn ip_policy(&self) -> IpLiteralPolicy;
}
#[derive(Clone, Copy, Debug)]
pub enum JarNullSite {
    Hash,
    LeftFile,
    RightFile,
}
impl JarNullSite {
    pub fn message(self) -> Text {
        text(&format!(
            "Cannot invoke \"String.indexOf(String)\" because \"{}\" is null",
            match self {
                Self::Hash => "file",
                Self::LeftFile => "file1",
                Self::RightFile => "file2",
            }
        ))
    }
}

#[derive(Debug)]
pub enum ObjectError<E> {
    Service(E),
    Construction(UrlError),
    /// The original JAR handler dereferences null file. The runtime adapter must
    /// create an actual NPE here; this is not a capability error or false result.
    NullJarFile(JarNullSite),
}

#[derive(Debug)]
pub(crate) struct Monitor {
    state: Mutex<(Option<std::thread::ThreadId>, usize)>,
    changed: Condvar,
}
impl Monitor {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new((None, 0)),
            changed: Condvar::new(),
        }
    }
    pub(crate) fn enter(&self) -> Guard<'_> {
        let current = std::thread::current().id();
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        while state.0.is_some_and(|owner| owner != current) {
            state = self.changed.wait(state).unwrap_or_else(|p| p.into_inner());
        }
        state.0 = Some(current);
        state.1 += 1;
        Guard {
            monitor: self,
            thread_bound: std::marker::PhantomData,
        }
    }
}
// The guard must never move to another thread. No payload/cache mutex is held
// for the duration of logical monitor ownership or across a service callback.
pub(crate) struct Guard<'a> {
    monitor: &'a Monitor,
    thread_bound: std::marker::PhantomData<std::rc::Rc<()>>,
}
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let mut state = self.monitor.state.lock().unwrap_or_else(|p| p.into_inner());
        assert_eq!(state.0, Some(std::thread::current().id()));
        state.1 -= 1;
        if state.1 == 0 {
            state.0 = None;
            self.monitor.changed.notify_all();
        }
    }
}
#[derive(Debug)]
struct Cache {
    hash: i32,
    address: Option<Arc<Address>>,
}
#[derive(Debug)]
pub(crate) struct Owner {
    pub(crate) parts: Parts,
    monitor: Monitor,
    cache: Mutex<Cache>,
}
impl Owner {
    pub(crate) fn new(parts: Parts) -> Self {
        Self {
            parts,
            monitor: Monitor::new(),
            cache: Mutex::new(Cache {
                hash: -1,
                address: None,
            }),
        }
    }
}
impl JavaUrl {
    /// Run while owning this URL's reentrant logical monitor. Any future Java
    /// synchronized(url) bridge must share THIS monitor. wait/notify are not yet
    /// admitted; a separate bridge monitor would violate the object contract.
    pub fn synchronized<R>(&self, body: impl FnOnce() -> R) -> R {
        let _guard = self.state.monitor.enter();
        body()
    }
    pub fn host_address<S: UrlServices>(
        &self,
        services: &S,
    ) -> Result<Option<Arc<Address>>, ObjectError<S::Error>> {
        self.synchronized(|| {
            if let Some(address) = self
                .state
                .cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .address
                .clone()
            {
                return Ok(Some(address));
            }
            if self.parts().host().is_empty() {
                return Ok(None);
            }
            let address = match services
                .resolve(self.parts().host())
                .map_err(ObjectError::Service)?
            {
                Resolution::Address(address) => Some(Arc::new(address)),
                Resolution::UnknownHost | Resolution::SecurityDenied => None,
            };
            // Reentrant resolver calls may have updated the cache. Java's outer
            // assignment stores a successful result; Java catches a failed lookup
            // before assignment and preserves any reentrant cache update.
            if address.is_some() {
                self.state
                    .cache
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .address = address.clone();
            }
            Ok(address)
        })
    }
    pub fn java_equals<S: UrlServices>(
        &self,
        other: Option<&Self>,
        services: &S,
    ) -> Result<bool, ObjectError<S::Error>> {
        let Some(other) = other else {
            return Ok(false);
        };
        if self.parts().fragment() != other.parts().fragment() {
            return Ok(false);
        }
        if !self.java_same_file(other, services)? {
            return Ok(false);
        }
        Ok(self.parts().handler() != BuiltinHandler::Ftp
            || self.parts().user_info() == other.parts().user_info())
    }
    pub fn java_same_file<S: UrlServices>(
        &self,
        other: &Self,
        services: &S,
    ) -> Result<bool, ObjectError<S::Error>> {
        if self.parts().handler() == BuiltinHandler::Jar {
            if !eq_ascii(self.parts().protocol(), "jar")
                || !eq_ascii(other.parts().protocol(), "jar")
            {
                return Ok(false);
            }
            let a = self
                .parts()
                .file()
                .ok_or(ObjectError::NullJarFile(JarNullSite::LeftFile))?;
            let b = other
                .parts()
                .file()
                .ok_or(ObjectError::NullJarFile(JarNullSite::RightFile))?;
            if let (Some(i), Some(j)) = (bang(a), bang(b)) {
                if a[i + 2..] != b[j + 2..] {
                    return Ok(false);
                }
                let left = Self::construct(Some(&a[..i]), services, services.ip_policy());
                // Java constructs left before right, and catches only MUE.
                let left = match left {
                    Ok(value) => value,
                    Err(UrlError::Malformed(_)) => return self.base_same_file(other, services),
                    Err(error) => return Err(ObjectError::Construction(error)),
                };
                let right = match Self::construct(Some(&b[..j]), services, services.ip_policy()) {
                    Ok(value) => value,
                    Err(UrlError::Malformed(_)) => return self.base_same_file(other, services),
                    Err(error) => return Err(ObjectError::Construction(error)),
                };
                // invokespecial superclass sameFile with THIS Jar handler; do
                // not dispatch back to embedded URL's handler (notably file).
                return self.base_same_file_operands(&left, &right, services);
            }
        }
        self.base_same_file(other, services)
    }
    fn base_same_file<S: UrlServices>(
        &self,
        other: &Self,
        services: &S,
    ) -> Result<bool, ObjectError<S::Error>> {
        self.base_same_file_operands(self, other, services)
    }
    fn base_same_file_operands<S: UrlServices>(
        &self,
        left: &Self,
        right: &Self,
        services: &S,
    ) -> Result<bool, ObjectError<S::Error>> {
        let a = left.parts();
        let b = right.parts();
        if !services
            .equals_ignore_case(a.protocol(), b.protocol())
            .map_err(ObjectError::Service)?
            || a.file() != b.file()
        {
            return Ok(false);
        }
        let port = |parts: &Parts| {
            if parts.port() == -1 {
                parts.default_port()
            } else {
                parts.port()
            }
        };
        if port(a) != port(b) {
            return Ok(false);
        }
        if self.parts().handler() == BuiltinHandler::File
            && ((a.host().is_empty()
                && services
                    .equals_ignore_case(b.host(), &text("localhost"))
                    .map_err(ObjectError::Service)?)
                || (b.host().is_empty()
                    && services
                        .equals_ignore_case(a.host(), &text("localhost"))
                        .map_err(ObjectError::Service)?))
        {
            return Ok(true);
        }
        let aa = left.host_address(services)?;
        let bb = right.host_address(services)?;
        match (aa, bb) {
            (Some(a), Some(b)) => Ok(a == b),
            _ => services
                .equals_ignore_case(a.host(), b.host())
                .map_err(ObjectError::Service),
        }
    }
    pub fn java_hash_code<S: UrlServices>(
        &self,
        services: &S,
    ) -> Result<i32, ObjectError<S::Error>> {
        self.synchronized(|| {
            let hash = self
                .state
                .cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .hash;
            if hash != -1 {
                return Ok(hash);
            }
            let p = self.parts();
            let mut hash = string_hash(p.protocol());
            if p.handler() == BuiltinHandler::Jar {
                let file = p
                    .file()
                    .ok_or(ObjectError::NullJarFile(JarNullSite::Hash))?;
                hash = hash.wrapping_add(if let Some(i) = bang(file) {
                    let prefix = &file[..i];
                    let inner = match Self::construct(Some(prefix), services, services.ip_policy())
                    {
                        Ok(url) => url.java_hash_code(services)?,
                        Err(UrlError::Malformed(_)) => string_hash(prefix),
                        Err(error) => return Err(ObjectError::Construction(error)),
                    };
                    inner.wrapping_add(string_hash(&file[i + 2..]))
                } else {
                    string_hash(file)
                });
            } else {
                hash = hash.wrapping_add(match self.host_address(services)? {
                    Some(address) => address.java_hash(),
                    None => string_hash(
                        &services
                            .lowercase_default(p.host())
                            .map_err(ObjectError::Service)?,
                    ),
                });
                if let Some(file) = p.file() {
                    hash = hash.wrapping_add(string_hash(file));
                }
                hash = hash.wrapping_add(if p.port() == -1 {
                    p.default_port()
                } else {
                    p.port()
                });
                if let Some(fragment) = p.fragment() {
                    hash = hash.wrapping_add(string_hash(fragment));
                }
            }
            self.state
                .cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .hash = hash;
            Ok(hash)
        })
    }
}
fn bang(value: &[u16]) -> Option<usize> {
    value
        .windows(2)
        .position(|v| v == [b'!' as u16, b'/' as u16])
}
fn string_hash(value: &[u16]) -> i32 {
    value
        .iter()
        .fold(0i32, |h, &u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}
