#![allow(dead_code)]
mod production {
    include!("../../../src/java_text.rs");
    include!("../../../src/java_string_identity.rs");
    include!("../../../src/java_utf16_string.rs");
    pub type JavaString = JavaUtf16String;
    include!("../../../src/java_casefold_table.rs");
    include!("../../../src/java_case_insensitive_order.rs");
    include!("../../../src/java_net_url_native.rs");
}
use java_net_url_runtime::resolver::*;
use java_net_url_runtime::{Address, IpLiteralPolicy, Resolution};
use production::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicI32, AtomicI64, AtomicUsize, Ordering},
};
fn text(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn decode(s: &str) -> Option<Vec<u16>> {
    match s {
        "NULL" => None,
        "-" => Some(vec![]),
        _ => Some(
            s.split(',')
                .map(|s| u16::from_str_radix(s, 16).unwrap())
                .collect(),
        ),
    }
}
fn address(a: &Address) -> String {
    let (family, bytes) = match a {
        Address::V4(b) => (4, b.as_slice()),
        Address::V6(b) => (6, b.as_slice()),
    };
    format!(
        "{family}:{}:{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        a.java_hash()
    )
}
fn policy(order: AddressOrder, v4only: bool) -> LookupPolicy {
    LookupPolicy::new(true, !v4only, order).unwrap()
}
fn profiles() -> [(
    &'static str,
    &'static str,
    &'static str,
    IpLiteralPolicy,
    &'static str,
); 7] {
    [
        (
            "default",
            "false",
            "false",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-default-expected.tsv"),
        ),
        (
            "v6first",
            "true",
            "false",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-v6first-expected.tsv"),
        ),
        (
            "system",
            "system",
            "false",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-system-expected.tsv"),
        ),
        (
            "v4only",
            "false",
            "true",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-v4only-expected.tsv"),
        ),
        (
            "ambiguous",
            "false",
            "false",
            IpLiteralPolicy::JavaCharacter,
            include_str!("fixtures/address-ambiguous-expected.tsv"),
        ),
        (
            "v4upper",
            "false",
            "TRUE",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-v4upper-expected.tsv"),
        ),
        (
            "systemfold",
            "ſystem",
            "false",
            IpLiteralPolicy::Ascii,
            include_str!("fixtures/address-systemfold-expected.tsv"),
        ),
    ]
}
fn native_backend(
    policy: LookupPolicy,
    ip: IpLiteralPolicy,
    file: &str,
) -> NativeNameBackend<JavaUrlHostText> {
    NativeNameBackend {
        text: JavaUrlHostText,
        policy,
        hosts_file: Some(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(file),
        ),
        ip,
    }
}
fn lookup_values(
    backend: &impl NameBackend,
    host: Option<&[u16]>,
    ip: IpLiteralPolicy,
    policy: LookupPolicy,
) -> Result<Vec<Address>, LookupFailure> {
    match route_host(host, ip) {
        HostRoute::Loopback => Ok(vec![policy.loopback()]),
        HostRoute::UnknownHost => Err(LookupFailure::UnknownHost),
        HostRoute::Numeric(a, scope) => match (&a, scope) {
            (Address::V6(bytes), NumericScope::Interface(name)) => {
                match LinuxInterfaces::for_policy(policy).valid_interface_scope(bytes, &name) {
                    Ok(true) => Ok(vec![a]),
                    Ok(false) => Err(LookupFailure::UnknownHost),
                    Err(e) => Err(LookupFailure::Capability(e)),
                }
            }
            _ => Ok(vec![a]),
        },
        HostRoute::Hostname(host) => backend.lookup(&host),
    }
}
fn result_values(result: Result<Vec<Address>, LookupFailure>) -> String {
    match result {
        Ok(values) => values.iter().map(address).collect::<Vec<_>>().join(";"),
        Err(LookupFailure::UnknownHost) => "ERROR:java.net.UnknownHostException".into(),
        Err(e) => panic!("unexpected capability {e:?}"),
    }
}
#[test]
fn actual_hosts_file_numeric_and_scope_results_match_seven_original_startup_profiles() {
    let inputs: Vec<_> = include_str!("fixtures/address-inputs.tsv")
        .lines()
        .collect();
    assert_eq!(inputs.len(), 68);
    let snapshot = NativeNetworkSnapshot::discover_linux().unwrap();
    for (name, pref6, pref4, ip, expected) in profiles() {
        let policy = snapshot
            .lookup_policy(&JavaUrlHostText, Some(&text(pref4)), Some(&text(pref6)))
            .unwrap();
        let mut expected = expected.lines();
        assert_eq!(
            expected.next().unwrap(),
            format!("POLICY\t{}", policy.characteristics()),
            "effective {name} startup snapshot {snapshot:?}; native/original must share socket availability"
        );
        let expected: Vec<_> = expected.collect();
        assert_eq!(expected.len(), inputs.len());
        let backend = native_backend(policy, ip, "address-hosts.txt");
        let resolver = AddressResolver::new(
            native_backend(policy, ip, "address-hosts.txt"),
            TimedCachePolicy::new(0, 0),
            NoSecurityManager,
            LinuxInterfaces::for_policy(policy),
            policy,
            ip,
        );
        for (row, expected) in inputs.iter().zip(expected) {
            let (id, units) = row.split_once('\t').unwrap();
            let units = decode(units);
            let result = result_values(lookup_values(&backend, units.as_deref(), ip, policy));
            assert_eq!(format!("{id}\t{result}"), expected, "profile{name}");
            let first = match resolver.resolve(units.as_deref()).unwrap() {
                Resolution::Address(a) => address(&a),
                Resolution::UnknownHost => "ERROR:java.net.UnknownHostException".into(),
                Resolution::SecurityDenied => panic!("unexpected denial"),
            };
            assert_eq!(
                first,
                result.split(';').next().unwrap(),
                "actual frontend profile{name} id{id}"
            );
        }
    }
}
struct NeverBackend;
impl NameBackend for NeverBackend {
    fn lookup(&self, _: &[u16]) -> Result<Vec<Address>, LookupFailure> {
        panic!("numeric path used backend")
    }
}
struct NoScopes;
impl ScopeLookup for NoScopes {
    fn valid_interface_scope(&self, _: &[u8; 16], _: &[u16]) -> Result<bool, ResolverError> {
        Err(ResolverError::NativeConfiguration("scope unavailable"))
    }
}
#[test]
fn numeric_routes_bypass_permission_and_cache_but_named_scopes_need_capability() {
    struct Deny;
    impl HostAccess for Deny {
        fn permitted(&self, _: &[u16]) -> Result<bool, ResolverError> {
            Ok(false)
        }
    }
    let r = AddressResolver::new(
        NeverBackend,
        TimedCachePolicy::new(30, 10),
        Deny,
        NoScopes,
        policy(AddressOrder::V4First, false),
        IpLiteralPolicy::Ascii,
    );
    assert!(matches!(
        r.resolve(Some(&text("127.1"))).unwrap(),
        Resolution::Address(Address::V4([127, 0, 0, 1]))
    ));
    assert!(matches!(
        r.resolve(Some(&text("hostname"))).unwrap(),
        Resolution::SecurityDenied
    ));
    assert!(matches!(
        r.resolve(Some(&text("::1%lo"))),
        Err(ResolverError::NativeConfiguration("scope unavailable"))
    ));
    assert!(matches!(
        r.resolve(Some(&text("::ffff:127.0.0.1%0"))).unwrap(),
        Resolution::UnknownHost
    ));
}
#[derive(Clone)]
struct Clock {
    now: Arc<AtomicI64>,
    positive: Arc<AtomicI32>,
    negative: Arc<AtomicI32>,
}
impl Clock {
    fn new(p: i32, n: i32) -> Self {
        Self {
            now: Arc::new(AtomicI64::new(0)),
            positive: Arc::new(AtomicI32::new(p)),
            negative: Arc::new(AtomicI32::new(n)),
        }
    }
}
impl CachePolicy for Clock {
    fn now_nanos(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
    fn ttl_seconds(&self, p: bool) -> Result<i32, ResolverError> {
        Ok(if p {
            self.positive.load(Ordering::SeqCst)
        } else {
            self.negative.load(Ordering::SeqCst)
        })
    }
}
#[derive(Clone)]
struct Backend {
    calls: Arc<AtomicUsize>,
    reply: Arc<Mutex<Result<Vec<Address>, LookupFailure>>>,
    callback: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
}
impl Backend {
    fn new() -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            reply: Arc::new(Mutex::new(Ok(vec![Address::V4([127, 0, 0, 1])]))),
            callback: Arc::new(Mutex::new(None)),
        }
    }
}
impl NameBackend for Backend {
    fn lookup(&self, _: &[u16]) -> Result<Vec<Address>, LookupFailure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let cb = self.callback.lock().unwrap().take();
        if let Some(cb) = cb {
            cb();
        }
        self.reply.lock().unwrap().clone()
    }
}
#[test]
fn process_cache_expiry_equality_is_live_and_keys_keep_case() {
    let b = Backend::new();
    let c = Clock::new(1, 1);
    let cache = NameCache::new(b.clone(), c.clone());
    cache.lookup(&text("host")).unwrap();
    c.now.store(1_000_000_000, Ordering::SeqCst);
    cache.lookup(&text("host")).unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
    c.now.store(1_000_000_001, Ordering::SeqCst);
    cache.lookup(&text("host")).unwrap();
    cache.lookup(&text("HOST")).unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 3);
}
#[test]
fn capabilities_are_not_cached_and_negative_ttl_is_independent() {
    let b = Backend::new();
    let c = Clock::new(-1, 1);
    let cache = NameCache::new(b.clone(), c.clone());
    *b.reply.lock().unwrap() = Err(LookupFailure::Capability(
        ResolverError::NativeConfiguration("missing backend"),
    ));
    assert!(matches!(
        cache.lookup(&text("h")),
        Err(LookupFailure::Capability(_))
    ));
    assert!(matches!(
        cache.lookup(&text("h")),
        Err(LookupFailure::Capability(_))
    ));
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
    *b.reply.lock().unwrap() = Err(LookupFailure::UnknownHost);
    assert!(matches!(
        cache.lookup(&text("h")),
        Err(LookupFailure::UnknownHost)
    ));
    *b.reply.lock().unwrap() = Ok(vec![Address::V4([127, 0, 0, 2])]);
    assert!(matches!(
        cache.lookup(&text("h")),
        Err(LookupFailure::UnknownHost)
    ));
    assert_eq!(b.calls.load(Ordering::SeqCst), 3);
    c.now.store(1_000_000_001, Ordering::SeqCst);
    assert!(cache.lookup(&text("h")).is_ok());
    assert_eq!(b.calls.load(Ordering::SeqCst), 4);
}
#[test]
fn reentrant_publication_survives_opposite_outer_success_or_failure() {
    for inner_unknown in [true, false] {
        let b = Backend::new();
        let cache = Arc::new(NameCache::new(b.clone(), Clock::new(-1, -1)));
        let nested = Arc::downgrade(&cache);
        let callback_b = b.clone();
        *b.callback.lock().unwrap() = Some(Box::new(move || {
            *callback_b.reply.lock().unwrap() = if inner_unknown {
                Err(LookupFailure::UnknownHost)
            } else {
                Ok(vec![Address::V4([127, 0, 0, 9])])
            };
            let inner = nested.upgrade().unwrap().lookup(&text("h"));
            assert_eq!(inner.is_err(), inner_unknown);
            *callback_b.reply.lock().unwrap() = if inner_unknown {
                Ok(vec![Address::V4([127, 0, 0, 1])])
            } else {
                Err(LookupFailure::UnknownHost)
            };
        }));
        let outer = cache.lookup(&text("h"));
        assert_eq!(outer.is_ok(), inner_unknown);
        let retained = cache.lookup(&text("h"));
        assert_eq!(retained.is_err(), inner_unknown);
        assert_eq!(b.calls.load(Ordering::SeqCst), 2);
        if !inner_unknown {
            assert_eq!(retained.unwrap(), vec![Address::V4([127, 0, 0, 9])]);
        }
    }
}
#[test]
fn concurrent_waiters_share_cached_success_but_ttl_zero_resolves_each_time() {
    for ttl in [0, -1] {
        let b = Backend::new();
        let cache = Arc::new(NameCache::new(b.clone(), Clock::new(ttl, ttl)));
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let release_rx = Mutex::new(release_rx);
        *b.callback.lock().unwrap() = Some(Box::new(move || {
            entered_tx.send(()).unwrap();
            release_rx.lock().unwrap().recv().unwrap();
        }));
        let first = cache.clone();
        let first = std::thread::spawn(move || first.lookup(&text("h")).unwrap());
        entered_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        let second = cache.clone();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let second = std::thread::spawn(move || {
            done_tx.send(second.lookup(&text("h")).unwrap()).unwrap();
        });
        assert!(matches!(
            done_rx.recv_timeout(std::time::Duration::from_millis(25)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        release_tx.send(()).unwrap();
        assert_eq!(
            first.join().unwrap(),
            done_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap()
        );
        second.join().unwrap();
        assert_eq!(b.calls.load(Ordering::SeqCst), if ttl == 0 { 2 } else { 1 });
    }
}
#[test]
fn security_is_checked_before_a_positive_cache_hit() {
    struct Access(Arc<AtomicUsize>);
    impl HostAccess for Access {
        fn permitted(&self, _: &[u16]) -> Result<bool, ResolverError> {
            Ok(self.0.fetch_add(1, Ordering::SeqCst) == 0)
        }
    }
    let b = Backend::new();
    let checks = Arc::new(AtomicUsize::new(0));
    let r = AddressResolver::new(
        b.clone(),
        Clock::new(-1, -1),
        Access(checks.clone()),
        NoScopes,
        policy(AddressOrder::V4First, false),
        IpLiteralPolicy::Ascii,
    );
    assert!(matches!(
        r.resolve(Some(&text("host"))).unwrap(),
        Resolution::Address(_)
    ));
    assert!(matches!(
        r.resolve(Some(&text("host"))).unwrap(),
        Resolution::SecurityDenied
    ));
    assert_eq!(checks.load(Ordering::SeqCst), 2);
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn actual_platform_provider_matches_fresh_original_observations() {
    let out = std::path::PathBuf::from(
        std::env::var_os("URL_NATIVE_ORACLE_DIR")
            .expect("use scripts/verify-native-url-runtime.py for platform observations"),
    );
    let inputs: Vec<_> = include_str!("fixtures/platform-inputs.tsv")
        .lines()
        .collect();
    assert_eq!(inputs.len(), 10);
    let snapshot = NativeNetworkSnapshot::discover_linux().unwrap();
    for (name, pref6, pref4, ip, _) in profiles() {
        let expected =
            std::fs::read_to_string(out.join(format!("original-platform-{name}.stdout"))).unwrap();
        let mut expected = expected.lines();
        let policy = snapshot
            .lookup_policy(&JavaUrlHostText, Some(&text(pref4)), Some(&text(pref6)))
            .unwrap();
        assert_eq!(
            expected.next().unwrap(),
            format!("POLICY\t{}", policy.characteristics())
        );
        let expected: Vec<_> = expected.collect();
        assert_eq!(expected.len(), inputs.len());
        let backend = NativeNameBackend {
            text: JavaUrlHostText,
            policy,
            hosts_file: None,
            ip,
        };
        for (row, expected) in inputs.iter().zip(expected) {
            let (id, input) = row.split_once('\t').unwrap();
            let input = decode(input);
            assert_eq!(
                format!(
                    "{id}\t{}",
                    result_values(lookup_values(&backend, input.as_deref(), ip, policy))
                ),
                expected,
                "platform profile{name}"
            );
        }
    }
}
fn observe<T: ToString, E: std::fmt::Debug>(result: Result<T, JavaNativeUrlError<E>>) -> String {
    match result {
        Ok(v) => v.to_string(),
        Err(JavaNativeUrlError::Object(java_net_url_runtime::ObjectError::NullJarFile(site))) => {
            format!(
                "ERROR:java.lang.NullPointerException:{}",
                String::from_utf16(&site.message()).unwrap()
            )
        }
        Err(e) => panic!("unexpected provider failure {e:?}"),
    }
}
#[test]
fn complete_real_string_services_and_resolver_match_original_url_object_operations() {
    let services = java_url_closed_native_services(
        JavaUrlNativeStartup {
            network: NativeNetworkSnapshot::discover_linux().unwrap(),
            prefer_ipv4_stack: Some(JavaString::from_units(text("false"))),
            prefer_ipv6_addresses: Some(JavaString::from_units(text("false"))),
            ip_policy: IpLiteralPolicy::Ascii,
            positive_ttl_seconds: 30,
            negative_ttl_seconds: 10,
            hosts_file: Some(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fixtures/object-hosts.txt"),
            ),
        },
        || Ok::<_, &'static str>(String::new()),
    )
    .unwrap();
    let inputs: Vec<_> = include_str!("fixtures/object-inputs.tsv").lines().collect();
    let expected: Vec<_> = include_str!("fixtures/object-expected.tsv")
        .lines()
        .collect();
    assert_eq!(inputs.len(), 32);
    assert_eq!(expected.len(), inputs.len());
    for (row, expected) in inputs.into_iter().zip(expected) {
        let row: Vec<_> = row.split('\t').collect();
        let a =
            JavaNativeUrl::construct(decode(row[1]).map(JavaString::from_units), services.clone())
                .unwrap();
        let b =
            JavaNativeUrl::construct(decode(row[2]).map(JavaString::from_units), services.clone())
                .unwrap();
        let actual = [
            row[0].into(),
            observe(a.java_equals(Some(&b))),
            observe(a.java_same_file(&b)),
            observe(a.java_hash_code()),
            observe(b.java_hash_code()),
            observe(a.java_equals(Some(&a))),
            observe(a.java_equals(None)),
        ]
        .join("\t");
        assert_eq!(actual, expected);
    }
}
#[test]
fn positive_url_cache_survives_process_expiry_but_fresh_urls_observe_new_answers() {
    let b = Backend::new();
    let clock = Clock::new(1, 1);
    let policy = policy(AddressOrder::V4First, false);
    let resolver = AddressResolver::new(
        b.clone(),
        clock.clone(),
        NoSecurityManager,
        NoScopes,
        policy,
        IpLiteralPolicy::Ascii,
    );
    let services = Arc::new(JavaUrlNativeServices::new(
        resolver,
        java_net_url_runtime::ClosedBuiltinHandlers,
        || Ok::<_, &'static str>(String::new()),
        IpLiteralPolicy::Ascii,
    ));
    let mk = || {
        JavaNativeUrl::construct(
            Some(JavaString::from_units(text("http://host/a"))),
            services.clone(),
        )
        .unwrap()
    };
    let a = mk();
    let hash = a.java_hash_code().unwrap();
    clock.now.store(1_000_000_001, Ordering::SeqCst);
    *b.reply.lock().unwrap() = Ok(vec![Address::V4([127, 0, 0, 2])]);
    let fresh = mk();
    assert_eq!(a.clone().java_hash_code().unwrap(), hash);
    assert!(!a.java_equals(Some(&fresh)).unwrap());
    assert_eq!(fresh.java_hash_code().unwrap(), hash.wrapping_add(1));
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
}

#[test]
fn empty_answers_and_completion_time_choose_the_correct_cache_policy() {
    let b = Backend::new();
    let c = Clock::new(-1, 0);
    let cache = NameCache::new(b.clone(), c.clone());
    *b.reply.lock().unwrap() = Ok(vec![]);
    assert!(matches!(
        cache.lookup(&text("empty")),
        Err(LookupFailure::UnknownHost)
    ));
    assert!(matches!(
        cache.lookup(&text("empty")),
        Err(LookupFailure::UnknownHost)
    ));
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
    let b = Backend::new();
    let c = Clock::new(0, 0);
    let cache = NameCache::new(b.clone(), c.clone());
    let read = c.clone();
    *b.callback.lock().unwrap() = Some(Box::new(move || {
        read.now.store(2_000_000_000, Ordering::SeqCst);
        read.positive.store(1, Ordering::SeqCst);
    }));
    cache.lookup(&text("h")).unwrap();
    c.now.store(3_000_000_000, Ordering::SeqCst);
    cache.lookup(&text("h")).unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 1);
    c.now.store(3_000_000_001, Ordering::SeqCst);
    cache.lookup(&text("h")).unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
}
#[test]
fn reentrant_zero_ttl_removal_prevents_outer_resurrection() {
    let b = Backend::new();
    let cache = Arc::new(NameCache::new(b.clone(), Clock::new(-1, 0)));
    let nested = Arc::downgrade(&cache);
    let read = b.clone();
    *b.callback.lock().unwrap() = Some(Box::new(move || {
        *read.reply.lock().unwrap() = Err(LookupFailure::UnknownHost);
        assert!(nested.upgrade().unwrap().lookup(&text("h")).is_err());
        *read.reply.lock().unwrap() = Ok(vec![Address::V4([127, 0, 0, 1])]);
    }));
    cache.lookup(&text("h")).unwrap();
    cache.lookup(&text("h")).unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 3);
}
#[test]
fn different_keys_do_not_block_and_panicking_backend_releases_the_flight() {
    let b = Backend::new();
    let cache = Arc::new(NameCache::new(b.clone(), Clock::new(-1, -1)));
    let (tx, rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    *b.callback.lock().unwrap() = Some(Box::new(move || {
        tx.send(()).unwrap();
        release_rx.lock().unwrap().recv().unwrap();
    }));
    let first = cache.clone();
    let first = std::thread::spawn(move || first.lookup(&text("h")));
    rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
    let second = cache.clone();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let second = std::thread::spawn(move || {
        done_tx.send(second.lookup(&text("another"))).unwrap();
    });
    assert!(
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
            .is_ok()
    );
    release_tx.send(()).unwrap();
    assert!(first.join().unwrap().is_ok());
    second.join().unwrap();
    *b.callback.lock().unwrap() = Some(Box::new(|| panic!("backend failed")));
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cache.lookup(&text("panic"))))
            .is_err()
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || tx.send(cache.lookup(&text("panic"))).unwrap());
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(2))
            .unwrap()
            .is_ok()
    );
    worker.join().unwrap();
}

#[test]
fn strict_hosts_file_scanner_read_boundaries_match_original_io_failures() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scanner-host-files");
    let mut files = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "bin"))
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), 13);
    let inputs: Vec<_> = include_str!("fixtures/scanner-inputs.tsv")
        .lines()
        .collect();
    assert_eq!(inputs.len(), 4);
    let policy = NativeNetworkSnapshot::discover_linux()
        .unwrap()
        .lookup_policy(&JavaUrlHostText, Some(&text("false")), Some(&text("false")))
        .unwrap();
    for file in files {
        let expected = std::fs::read_to_string(file.with_extension("tsv")).unwrap();
        let mut expected = expected.lines();
        assert_eq!(
            expected.next().unwrap(),
            format!("POLICY\t{}", policy.characteristics())
        );
        let expected: Vec<_> = expected.collect();
        assert_eq!(expected.len(), inputs.len());
        let backend = NativeNameBackend {
            text: JavaUrlHostText,
            policy,
            hosts_file: Some(file.clone()),
            ip: IpLiteralPolicy::Ascii,
        };
        for (input, expected) in inputs.iter().zip(expected) {
            let (id, host) = input.split_once('\t').unwrap();
            let host = decode(host).unwrap();
            assert_eq!(
                format!(
                    "{id}\t{}",
                    result_values(lookup_values(
                        &backend,
                        Some(&host),
                        IpLiteralPolicy::Ascii,
                        policy
                    ))
                ),
                expected,
                "scanner file{file:?}"
            );
        }
    }
}

#[test]
fn real_mutable_hosts_file_cache_traces_match_original_zero_and_forever_policies() {
    let out = std::path::PathBuf::from(
        std::env::var_os("URL_NATIVE_ORACLE_DIR").expect("use maintained native URL verification"),
    );
    for (label, ttl) in [("zero", 0), ("forever", -1)] {
        let path = out.join(format!("native-cache-{label}.hosts"));
        std::fs::write(&path, "127.0.0.2 cache-host\n").unwrap();
        let services = java_url_closed_native_services(
            JavaUrlNativeStartup {
                network: NativeNetworkSnapshot::discover_linux().unwrap(),
                prefer_ipv4_stack: Some(JavaString::from_units(text("false"))),
                prefer_ipv6_addresses: Some(JavaString::from_units(text("false"))),
                ip_policy: IpLiteralPolicy::Ascii,
                positive_ttl_seconds: ttl,
                negative_ttl_seconds: ttl,
                hosts_file: Some(path.clone()),
            },
            || Ok::<_, &'static str>(String::new()),
        )
        .unwrap();
        let resolve =
            |host: &str| match java_net_url_runtime::UrlServices::resolve(&*services, &text(host))
                .unwrap()
            {
                Resolution::Address(a) => address(&a),
                Resolution::UnknownHost => "ERROR:java.net.UnknownHostException".into(),
                Resolution::SecurityDenied => panic!("unexpected denial"),
            };
        let mut actual = vec![format!("positive-before\t{}", resolve("cache-host"))];
        let old = JavaNativeUrl::construct(
            Some(JavaString::from_units(text("http://cache-host/a"))),
            services.clone(),
        )
        .unwrap();
        actual.push(format!(
            "url-hash-before\t{}",
            old.java_hash_code().unwrap()
        ));
        std::fs::write(&path, "127.0.0.3 cache-host\n").unwrap();
        actual.push(format!("positive-after\t{}", resolve("cache-host")));
        actual.push(format!("url-hash-after\t{}", old.java_hash_code().unwrap()));
        let fresh = JavaNativeUrl::construct(
            Some(JavaString::from_units(text("http://cache-host/a"))),
            services.clone(),
        )
        .unwrap();
        actual.push(format!(
            "url-equals-fresh\t{}",
            old.java_equals(Some(&fresh)).unwrap()
        ));
        actual.push(format!("negative-before\t{}", resolve("becomes-known")));
        std::fs::write(&path, "127.0.0.3 cache-host\n127.0.0.4 becomes-known\n").unwrap();
        actual.push(format!("negative-after\t{}", resolve("becomes-known")));
        assert_eq!(actual.len(), 7);
        let expected =
            std::fs::read_to_string(out.join(format!("original-address-cache-{label}.stdout")))
                .unwrap();
        assert_eq!(actual.join("\n") + "\n", expected);
    }
}

#[test]
fn deferred_cache_policy_captures_both_values_once_and_clock_does_not_initialize_it() {
    let reads = Arc::new(AtomicUsize::new(0));
    let values = Arc::new(Mutex::new((7, 9)));
    let source_reads = reads.clone();
    let source_values = values.clone();
    let policy = DeferredCachePolicy::new(move || {
        source_reads.fetch_add(1, Ordering::SeqCst);
        Ok(*source_values.lock().unwrap())
    });
    policy.now_nanos();
    policy.now_nanos();
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    assert_eq!(policy.ttl_seconds(false), Ok(9));
    *values.lock().unwrap() = (17, 19);
    assert_eq!(policy.ttl_seconds(true), Ok(7));
    assert_eq!(policy.ttl_seconds(false), Ok(9));
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    let clamped = DeferredCachePolicy::new(|| Ok((-30, -2)));
    assert_eq!(clamped.ttl_seconds(true), Ok(-1));
    assert_eq!(clamped.ttl_seconds(false), Ok(-1));
}

#[test]
fn deferred_cache_policy_is_first_read_after_success_or_unknown_host_completion() {
    for unknown in [false, true] {
        let backend = Backend::new();
        if unknown {
            *backend.reply.lock().unwrap() = Err(LookupFailure::UnknownHost);
        }
        let reads = Arc::new(AtomicUsize::new(0));
        let values = Arc::new(Mutex::new((-1, -1)));
        let callback_reads = reads.clone();
        let callback_values = values.clone();
        *backend.callback.lock().unwrap() = Some(Box::new(move || {
            assert_eq!(callback_reads.load(Ordering::SeqCst), 0);
            *callback_values.lock().unwrap() = (0, 0);
        }));
        let source_reads = reads.clone();
        let source_values = values.clone();
        let backend_calls = backend.calls.clone();
        let policy = DeferredCachePolicy::new(move || {
            assert_eq!(backend_calls.load(Ordering::SeqCst), 1);
            source_reads.fetch_add(1, Ordering::SeqCst);
            Ok(*source_values.lock().unwrap())
        });
        let cache = NameCache::new(backend.clone(), policy);
        let first = cache.lookup(&text("phase-host"));
        assert_eq!(first.is_err(), unknown);
        if unknown {
            assert_eq!(first, Err(LookupFailure::UnknownHost));
        }
        *values.lock().unwrap() = (-1, -1);
        for _ in 0..2 {
            let next = cache.lookup(&text("phase-host"));
            assert_eq!(next.is_err(), unknown);
        }
        // Both zero policies were captured after completion. Later forever
        // values cannot suppress another backend call for either outcome.
        assert_eq!(backend.calls.load(Ordering::SeqCst), 3);
        assert_eq!(reads.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn deferred_policy_capability_failure_is_retained_without_negative_cache_publication() {
    for unknown in [false, true] {
        let backend = Backend::new();
        if unknown {
            *backend.reply.lock().unwrap() = Err(LookupFailure::UnknownHost);
        }
        let reads = Arc::new(AtomicUsize::new(0));
        let broken = Arc::new(AtomicUsize::new(1));
        let source_reads = reads.clone();
        let source_broken = broken.clone();
        let policy = DeferredCachePolicy::new(move || {
            source_reads.fetch_add(1, Ordering::SeqCst);
            if source_broken.load(Ordering::SeqCst) != 0 {
                Err(ResolverError::NativeConfiguration(
                    "cache policy unavailable",
                ))
            } else {
                Ok((-1, -1))
            }
        });
        let cache = NameCache::new(backend.clone(), policy);
        for _ in 0..2 {
            assert_eq!(
                cache.lookup(&text("policy-host")),
                Err(LookupFailure::Capability(
                    ResolverError::NativeConfiguration("cache policy unavailable")
                ))
            );
            broken.store(0, Ordering::SeqCst);
        }
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(backend.calls.load(Ordering::SeqCst), 2);
        // A distinct key receives the same retained native configuration error,
        // rather than an invented Java UnknownHost or a cached successful value.
        assert_eq!(
            cache.lookup(&text("another-host")),
            Err(LookupFailure::Capability(
                ResolverError::NativeConfiguration("cache policy unavailable")
            ))
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(backend.calls.load(Ordering::SeqCst), 3);
    }
}

#[test]
fn actual_cache_policy_property_parsing_matches_fresh_original_processes() {
    let out = std::path::PathBuf::from(
        std::env::var_os("URL_NATIVE_ORACLE_DIR").expect("use maintained native URL verification"),
    );
    let inputs = include_str!("fixtures/cache-policy-inputs.tsv")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(inputs.len(), 39);
    for row in inputs {
        let row = row.split('\t').collect::<Vec<_>>();
        assert_eq!(row.len(), 5);
        let security_positive = decode(row[1]);
        let security_negative = decode(row[2]);
        let system_positive = decode(row[3]);
        let system_negative = decode(row[4]);
        let (positive, negative) = closed_cache_ttls_from_properties(
            |key| match key {
                "networkaddress.cache.ttl" => Ok(security_positive.clone()),
                "networkaddress.cache.negative.ttl" => Ok(security_negative.clone()),
                _ => panic!("unexpected security property {key}"),
            },
            |key| match key {
                "sun.net.inetaddr.ttl" => Ok(system_positive.clone()),
                "sun.net.inetaddr.negative.ttl" => Ok(system_negative.clone()),
                // The original oracle installs these wrong-namespace values
                // for every input; they cannot replace Security properties.
                "networkaddress.cache.ttl" => Ok(Some(text("31415"))),
                "networkaddress.cache.negative.ttl" => Ok(Some(text("27182"))),
                _ => panic!("unexpected system property {key}"),
            },
        )
        .unwrap();
        let actual = format!("{}\t{positive}\t{negative}\n", row[0]);
        let original =
            std::fs::read_to_string(out.join(format!("original-cache-policy-{}.stdout", row[0])))
                .unwrap();
        assert_eq!(actual, original, "property case {}", row[0]);
    }
    // A reader capability failure is never parsed as absent/invalid input.
    assert_eq!(
        closed_cache_ttls_from_properties(
            |_| Err(ResolverError::NativeConfiguration(
                "security properties unavailable"
            )),
            |_| panic!("capability failure cannot request System fallback")
        ),
        Err(ResolverError::NativeConfiguration(
            "security properties unavailable"
        ))
    );
    assert_eq!(
        closed_cache_ttls_from_properties(
            |_| Ok(None),
            |_| Err(ResolverError::NativeConfiguration(
                "system properties unavailable"
            ))
        ),
        Err(ResolverError::NativeConfiguration(
            "system properties unavailable"
        ))
    );
    assert_eq!(
        closed_cache_ttls_from_properties(
            |_| Ok(Some(text("7"))),
            |_| panic!("valid Security values cannot request System fallback")
        ),
        Ok((7, 7))
    );
}
