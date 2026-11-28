//! Linux LP64 libc ABI, matching pinned libnet getaddrinfo flags/family policy.
use super::*;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
#[repr(C)]
struct SockAddr {
    family: u16,
    data: [u8; 14],
}
#[repr(C)]
struct SockAddrIn {
    family: u16,
    port: u16,
    address: [u8; 4],
    zero: [u8; 8],
}
#[repr(C)]
struct SockAddrIn6 {
    family: u16,
    port: u16,
    flow: u32,
    address: [u8; 16],
    scope: u32,
}
#[repr(C)]
struct AddrInfo {
    flags: c_int,
    family: c_int,
    socktype: c_int,
    protocol: c_int,
    len: u32,
    address: *mut SockAddr,
    canonical: *mut c_char,
    next: *mut AddrInfo,
}
#[repr(C)]
struct IfAddrs {
    next: *mut IfAddrs,
    name: *mut c_char,
    flags: u32,
    address: *mut SockAddr,
    netmask: *mut SockAddr,
    extra: *mut SockAddr,
    data: *mut c_void,
}
unsafe extern "C" {
    fn getsockname(fd: c_int, address: *mut SockAddr, len: *mut u32) -> c_int;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn getaddrinfo(
        host: *const c_char,
        service: *const c_char,
        hints: *const AddrInfo,
        out: *mut *mut AddrInfo,
    ) -> c_int;
    fn freeaddrinfo(info: *mut AddrInfo);
    fn getifaddrs(out: *mut *mut IfAddrs) -> c_int;
    fn freeifaddrs(info: *mut IfAddrs);
}
#[allow(dead_code)]
#[path = "../../../../src/java_text.rs"]
mod java_text;
fn native_text(units: &[u16]) -> Result<CString, ResolverError> {
    // Pinned Linux JNU UTF8 String.getBytes semantics: '?' replacement for
    // malformed UTF16 and ordinary zero bytes, then C-string termination.
    let mut bytes = vec![0; units.len() * 3];
    let step = java_text::java_utf8_encode_into(units, &mut bytes, true);
    assert_eq!(step.status, java_text::JavaUtf8EncodeStatus::Underflow);
    bytes.truncate(step.produced);
    if let Some(zero) = bytes.iter().position(|&b| b == 0) {
        bytes.truncate(zero);
    }
    Ok(CString::new(bytes).expect("native prefix has no zero"))
}
pub(super) fn lookup(host: &[u16], policy: LookupPolicy) -> Result<Vec<Address>, LookupFailure> {
    let host = native_text(host).map_err(LookupFailure::Capability)?;
    let family = match (policy.ipv4, policy.ipv6) {
        (true, true) => 0,
        (true, false) => 2,
        (false, true) => 10,
        _ => {
            return Err(LookupFailure::Capability(
                ResolverError::NativeConfiguration("no address family"),
            ));
        }
    };
    let hints = AddrInfo {
        flags: 2,
        family,
        socktype: 0,
        protocol: 0,
        len: 0,
        address: std::ptr::null_mut(),
        canonical: std::ptr::null_mut(),
        next: std::ptr::null_mut(),
    };
    let mut head = std::ptr::null_mut();
    // SAFETY: CString and hints live through the call; libc owns the output list.
    if unsafe { getaddrinfo(host.as_ptr(), std::ptr::null(), &hints, &mut head) } != 0 {
        return Err(LookupFailure::UnknownHost);
    }
    struct List(*mut AddrInfo);
    impl Drop for List {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { freeaddrinfo(self.0) }
            }
        }
    }
    let _list = List(head);
    let mut addresses = Vec::new();
    let mut current = head;
    while !current.is_null() {
        // SAFETY: nodes and sockaddr lengths are furnished by successful libc.
        let node = unsafe { &*current };
        let address = if node.address.is_null() {
            None
        } else {
            match node.family {
                2 if node.len as usize >= std::mem::size_of::<SockAddrIn>() => {
                    Some(Address::V4(unsafe {
                        (*node.address.cast::<SockAddrIn>()).address
                    }))
                }
                10 if node.len as usize >= std::mem::size_of::<SockAddrIn6>() => {
                    Some(Address::V6(unsafe {
                        (*node.address.cast::<SockAddrIn6>()).address
                    }))
                }
                _ => None,
            }
        };
        if let Some(address) = address {
            if !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        current = node.next;
    }
    let addresses = policy.order(addresses);
    if addresses.is_empty() {
        Err(LookupFailure::UnknownHost)
    } else {
        Ok(addresses)
    }
}
pub(super) fn interface_scope(address: &[u8; 16], name: &[u16]) -> Result<bool, ResolverError> {
    let name = native_text(name)?;
    let mut head = std::ptr::null_mut();
    if unsafe { getifaddrs(&mut head) } != 0 {
        // The implemented interface API's SocketException is caught by pinned
        // Inet6Address.initstr and converted to UnknownHostException. A missing
        // scope implementation/configuration remains a separate capability error.
        return Ok(false);
    }
    struct List(*mut IfAddrs);
    impl Drop for List {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { freeifaddrs(self.0) }
            }
        }
    }
    let _list = List(head);
    let mut current = head;
    let link_local = |a: &[u8; 16]| a[0] == 0xfe && a[1] & 0xc0 == 0x80;
    let site_local = |a: &[u8; 16]| a[0] == 0xfe && a[1] & 0xc0 == 0xc0;
    while !current.is_null() {
        let item = unsafe { &*current };
        if !item.name.is_null()
            && !item.address.is_null()
            && unsafe { CStr::from_ptr(item.name) } == name.as_c_str()
            && unsafe { (*item.address).family } == 10
        {
            let candidate = unsafe { (*item.address.cast::<SockAddrIn6>()).address };
            if (!link_local(address) || link_local(&candidate))
                && (!site_local(address) || site_local(&candidate))
            {
                return Ok(true);
            }
        }
        current = item.next;
    }
    Ok(false)
}

pub(super) fn family_available(family: i32) -> bool {
    let fd = unsafe { socket(family, 1, 0) };
    if fd < 0 {
        return false;
    }
    unsafe { close(fd) };
    true
}

pub(super) fn ipv6_available() -> bool {
    let fd = unsafe { socket(10, 1, 0) };
    if fd < 0 {
        return false;
    }
    struct Socket(i32);
    impl Drop for Socket {
        fn drop(&mut self) {
            unsafe { close(self.0) };
        }
    }
    let _socket = Socket(fd);
    // libnet rejects IPv6 for an inetd process with an IPv4 socket on stdin.
    let mut address = SockAddrIn6 {
        family: 0,
        port: 0,
        flow: 0,
        address: [0; 16],
        scope: 0,
    };
    let mut length = std::mem::size_of::<SockAddrIn6>() as u32;
    if unsafe { getsockname(0, (&mut address as *mut SockAddrIn6).cast(), &mut length) } == 0
        && address.family == 2
    {
        return false;
    }
    match std::fs::read("/proc/net/if_inet6") {
        Ok(bytes) if !bytes.is_empty() => {}
        _ => return false,
    }
    !unsafe { dlsym(std::ptr::null_mut(), c"inet_pton".as_ptr()) }.is_null()
}
