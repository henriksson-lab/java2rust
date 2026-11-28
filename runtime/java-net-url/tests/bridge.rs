#![allow(dead_code)]
// The actual emitted carrier and pinned text kernels, not a probe substitute.
mod production {
    include!("../../../src/java_text.rs");
    include!("../../../src/java_string_identity.rs");
    include!("../../../src/java_utf16_string.rs");
    pub type JavaString = JavaUtf16String;
    include!("../../../src/java_casefold_table.rs");
    include!("../../../src/java_case_insensitive_order.rs");
    pub mod java_process_locale {
        include!("../../../src/java_process_locale.rs");
    }
    impl java_process_locale::JavaProcessText for JavaString {
        fn units(&self) -> &[u16] {
            self.units()
        }
        fn from_units(value: Vec<u16>) -> Self {
            Self::from_units(value)
        }
    }
    include!("../../../src/java_net_url_native.rs");
}
use java_net_url_runtime::{ClosedBuiltinHandlers, IpLiteralPolicy, Resolution, UrlServices};
use production::*;
use std::sync::Arc;
struct NoResolution;
impl JavaUrlNativeResolver for NoResolution {
    type Error = &'static str;
    fn resolve(&self, _: &[u16]) -> Result<Resolution, Self::Error> {
        Err("no resolver capability")
    }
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
fn string(s: &str) -> JavaString {
    JavaString::from_units(s.encode_utf16().collect())
}
fn root() -> Result<String, &'static str> {
    Ok(String::new())
}
type Services = JavaUrlNativeServices<
    NoResolution,
    ClosedBuiltinHandlers,
    fn() -> Result<String, &'static str>,
>;
fn world() -> Arc<Services> {
    Arc::new(JavaUrlNativeServices::new(
        NoResolution,
        ClosedBuiltinHandlers,
        root as fn() -> _,
        IpLiteralPolicy::Ascii,
    ))
}
fn url(s: &str, world: Arc<Services>) -> JavaNativeUrl<Services> {
    JavaNativeUrl::construct(Some(string(s)), world).unwrap()
}
fn fields<S: UrlServices>(url: &JavaNativeUrl<S>) -> [Option<JavaString>; 8] {
    [
        Some(url.get_protocol()),
        url.get_authority(),
        url.get_user_info(),
        Some(url.get_host()),
        url.get_path(),
        url.get_query(),
        url.get_ref(),
        url.get_file(),
    ]
}
fn same(a: &Option<JavaString>, b: &Option<JavaString>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.java_identity_eq(b),
        (None, None) => true,
        _ => false,
    }
}
#[test]
fn real_strings_match_every_original_getter_reference_observation() {
    let mut successes = 0;
    let world = world();
    let inputs: Vec<_> = include_str!("fixtures/absolute-inputs.tsv")
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let expected: Vec<_> = include_str!("fixtures/getter-identities.tsv")
        .lines()
        .collect();
    let scalar: Vec<_> = include_str!("fixtures/absolute-expected.tsv")
        .lines()
        .collect();
    assert_eq!(inputs.len(), 201);
    assert_eq!(expected.len(), inputs.len());
    assert_eq!(scalar.len(), inputs.len());
    for ((input, expected), scalar) in inputs.into_iter().zip(expected).zip(scalar) {
        let (id, input) = input.split_once('\t').unwrap();
        let input = decode(input).map(JavaString::from_units);
        let first = JavaNativeUrl::construct(input.clone(), world.clone());
        let actual = match first {
            Err(_) => format!("{id}\tERROR"),
            Ok(first) => {
                successes += 1;
                let second = JavaNativeUrl::construct(
                    input
                        .as_ref()
                        .map(|s| JavaString::from_units(s.units().to_vec())),
                    world.clone(),
                )
                .unwrap();
                let scalar: Vec<_> = scalar.split('\t').collect();
                assert_eq!(scalar[0], id);
                assert_eq!(scalar[1], "OK");
                let a = fields(&first);
                for (field, col) in a.iter().zip([2, 3, 4, 5, 8, 9, 10, 11]) {
                    assert_eq!(
                        field
                            .as_ref()
                            .map_or_else(|| "NULL".to_string(), |s| encode(s.units())),
                        scalar[col],
                        "{id} column {col}"
                    );
                }
                assert_eq!(first.get_port().to_string(), scalar[6]);
                assert_eq!(first.get_default_port().to_string(), scalar[7]);
                assert_eq!(encode(first.to_external_form().units()), scalar[12]);
                let b = fields(&first.clone());
                let c = fields(&second);
                let repeated = (0..8)
                    .map(|i| if same(&a[i], &b[i]) { '1' } else { '0' })
                    .collect::<String>();
                let empty = (0..8)
                    .map(|i| {
                        if a[i]
                            .as_ref()
                            .is_some_and(|s| s.java_identity_eq(JavaString::empty_ref()))
                        {
                            '1'
                        } else {
                            '0'
                        }
                    })
                    .collect::<String>();
                let mut shared = String::new();
                for i in 0..8 {
                    for j in i + 1..8 {
                        if a[i].is_some() && same(&a[i], &a[j]) {
                            shared.push_str(&format!("{i}={j},"));
                        }
                    }
                }
                let external = first.to_external_form();
                format!(
                    "{id}\tOK\t{repeated}\t{shared}\t{empty}\t{}\t{}\t{}",
                    same(&a[0], &c[0]),
                    !external.java_identity_eq(&first.to_external_form()),
                    input.as_ref().is_some_and(|s| external.java_identity_eq(s))
                )
            }
        };
        assert_eq!(actual, expected, "{id}");
    }
    assert_eq!(successes, 98);
}
#[test]
fn retained_carriers_survive_inputs_world_handles_and_url_aliases() {
    let world = world();
    let input = string("http://example/a");
    let original = JavaNativeUrl::construct(Some(input.clone()), world.clone()).unwrap();
    let path = original.get_path().unwrap();
    let alias = original.clone();
    let identity = original.reference_identity();
    assert!(path.java_identity_eq(&original.get_file().unwrap()));
    drop(input);
    drop(original);
    drop(world);
    assert_eq!(identity, alias.reference_identity());
    assert!(path.java_identity_eq(&alias.get_path().unwrap()));
    let closure = move || alias.get_file().unwrap();
    assert!(path.java_identity_eq(&std::thread::spawn(closure).join().unwrap()));
}
#[test]
fn equal_private_strings_remain_distinct_and_external_forms_are_fresh() {
    let world = world();
    let a = url("http://same@same/same?same#same", world.clone());
    let b = url("http://same@same/same?same#same", world);
    assert!(a.get_host().java_equals(&a.get_user_info().unwrap()));
    assert!(!a.get_host().java_identity_eq(&a.get_user_info().unwrap()));
    assert!(!a.get_protocol().java_identity_eq(&b.get_protocol()));
    assert!(!a.to_external_form().java_identity_eq(&a.java_to_string()));
}
#[test]
fn operation_world_is_retained_and_mismatches_are_capability_errors() {
    let world = world();
    let a = url("file:/a", world.clone());
    let alias = a.clone();
    drop(world);
    assert!(a.java_equals(Some(&alias)).unwrap());
    assert!(a.same_reference(&alias));
    let b = url("file:/a", crate::world());
    assert!(matches!(
        a.java_equals(Some(&b)),
        Err(JavaNativeUrlError::DifferentServiceWorld)
    ));
    assert!(!a.java_equals(None).unwrap());
    assert!(matches!(
        url("http://host/a", crate::world()).java_hash_code(),
        Err(JavaNativeUrlError::Object(
            java_net_url_runtime::ObjectError::Service(JavaUrlNativeServiceError::Resolver(
                "no resolver capability"
            ))
        ))
    ));
}
#[test]
fn native_text_service_preserves_simple_fold_and_utf16_edge_cases() {
    let world = world();
    for (a, b, expected) in [
        ("İ", "i", true),
        ("ı", "I", true),
        ("Σ", "ς", true),
        ("ß", "SS", false),
        ("\u{10400}", "\u{10428}", true),
    ] {
        assert_eq!(
            world
                .equals_ignore_case(string(a).units(), string(b).units())
                .unwrap(),
            expected
        );
    }
    assert!(!world.equals_ignore_case(&[0xd800], &[0xd801]).unwrap());
    assert!(world.equals_ignore_case(&[0xd800], &[0xd800]).unwrap());
}

fn encode(s: &[u16]) -> String {
    if s.is_empty() {
        "-".into()
    } else {
        s.iter()
            .map(|u| format!("{u:04x}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}
#[test]
fn native_text_services_match_fresh_original_unicode_and_locale_observations() {
    use java_text_case_runtime::locale::Locale;
    use java_text_case_runtime::locale_defaults::{Category, LocaleDefaults};
    let defaults = Arc::new(LocaleDefaults::new(Locale::ROOT));
    struct HostsFileAbsence;
    impl JavaUrlNativeResolver for HostsFileAbsence {
        type Error = &'static str;
        fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error> {
            if ["I-NOT-IN-HOSTS", "İ-host", "i-host"]
                .iter()
                .any(|name| host == string(name).units())
            {
                Ok(Resolution::UnknownHost)
            } else {
                Err("unproved resolver input")
            }
        }
    }
    let world = Arc::new(JavaUrlNativeServices::new(
        HostsFileAbsence,
        ClosedBuiltinHandlers,
        java_url_shared_locale_reader(defaults.clone()),
        IpLiteralPolicy::Ascii,
    ));
    let mut actual = Vec::new();
    for row in include_str!("fixtures/text-inputs.tsv").lines() {
        let row = row.split('\t').collect::<Vec<_>>();
        let a = decode(row[1]).unwrap();
        let b = decode(row[2]).unwrap();
        let locale = if row[3] == "und" {
            Locale::ROOT
        } else {
            Locale::from_legacy_parts(&row[3].encode_utf16().collect::<Vec<_>>(), &[], &[], false)
        };
        defaults.set_generic(Some(locale)).unwrap();
        actual.push(format!(
            "{}\t{}\t{}",
            row[0],
            world.equals_ignore_case(&a, &b).unwrap(),
            encode(&world.lowercase_default(&a).unwrap())
        ));
    }
    defaults.set_generic(Some(Locale::ROOT)).unwrap();
    let tr = Locale::from_legacy_parts(&[b't' as u16, b'r' as u16], &[], &[], false);
    defaults
        .set_category(Some(Category::Format), Some(tr.clone()))
        .unwrap();
    let before =
        JavaNativeUrl::construct(Some(string("http://I-NOT-IN-HOSTS/a")), world.clone()).unwrap();
    actual.push(format!("format-only\t{}", before.java_hash_code().unwrap()));
    let deferred =
        JavaNativeUrl::construct(Some(string("http://I-NOT-IN-HOSTS/a")), world.clone()).unwrap();
    defaults.set_generic(Some(tr)).unwrap();
    actual.push(format!(
        "generic-tr\t{}",
        deferred.java_hash_code().unwrap()
    ));
    defaults.set_generic(Some(Locale::ROOT)).unwrap();
    actual.push(format!(
        "cached-tr\t{}",
        deferred.clone().java_hash_code().unwrap()
    ));
    let fresh =
        JavaNativeUrl::construct(Some(string("http://I-NOT-IN-HOSTS/a")), world.clone()).unwrap();
    actual.push(format!("fresh-root\t{}", fresh.java_hash_code().unwrap()));
    let a = JavaNativeUrl::construct(Some(string("http://İ-host/a")), world.clone()).unwrap();
    let b = JavaNativeUrl::construct(Some(string("http://i-host/a")), world).unwrap();
    actual.push(format!(
        "unicode-url\t{}\t{}\t{}\t{}",
        a.java_equals(Some(&b)).unwrap(),
        a.java_same_file(&b).unwrap(),
        a.java_hash_code().unwrap(),
        b.java_hash_code().unwrap()
    ));
    assert_eq!(actual.len(), 19);
    assert_eq!(
        actual.join("\n") + "\n",
        include_str!("fixtures/text-expected.tsv")
    );
}
#[test]
fn locale_capability_failure_propagates_without_caching_a_fake_lowercase_hash() {
    struct Absent;
    impl JavaUrlNativeResolver for Absent {
        type Error = &'static str;
        fn resolve(&self, _: &[u16]) -> Result<Resolution, Self::Error> {
            Ok(Resolution::UnknownHost)
        }
    }
    let world = Arc::new(JavaUrlNativeServices::new(
        Absent,
        ClosedBuiltinHandlers,
        || Err::<String, _>("locale unavailable"),
        IpLiteralPolicy::Ascii,
    ));
    let a = JavaNativeUrl::construct(Some(string("http://I-NOT-IN-HOSTS/a")), world).unwrap();
    assert!(matches!(
        a.java_hash_code(),
        Err(JavaNativeUrlError::Object(
            java_net_url_runtime::ObjectError::Service(JavaUrlNativeServiceError::Locale(
                "locale unavailable"
            ))
        ))
    ));
}

#[test]
fn alias_hashing_uses_the_same_monitor_as_the_typed_string_bridge() {
    let a = url("file:/a", world());
    let b = a.clone();
    let (start_tx, start_rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let worker = a.synchronized(|| {
        let worker = std::thread::spawn(move || {
            start_tx.send(()).unwrap();
            done_tx.send(b.java_hash_code().unwrap()).unwrap();
        });
        start_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        assert!(matches!(
            done_rx.recv_timeout(std::time::Duration::from_millis(25)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        worker
    });
    assert_eq!(
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap(),
        3144589
    );
    worker.join().unwrap();
}
#[test]
fn locale_failure_can_recover_and_resolved_host_never_requests_locale() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Resolver(bool);
    impl JavaUrlNativeResolver for Resolver {
        type Error = &'static str;
        fn resolve(&self, _: &[u16]) -> Result<Resolution, Self::Error> {
            Ok(if self.0 {
                Resolution::Address(java_net_url_runtime::Address::V4([127, 0, 0, 1]))
            } else {
                Resolution::UnknownHost
            })
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let read = calls.clone();
    let world = Arc::new(JavaUrlNativeServices::new(
        Resolver(false),
        ClosedBuiltinHandlers,
        move || {
            if read.fetch_add(1, Ordering::SeqCst) == 0 {
                Err("locale not ready")
            } else {
                Ok(String::new())
            }
        },
        IpLiteralPolicy::Ascii,
    ));
    let a = JavaNativeUrl::construct(Some(string("http://I-NOT-IN-HOSTS/a")), world).unwrap();
    assert!(matches!(
        a.java_hash_code(),
        Err(JavaNativeUrlError::Object(
            java_net_url_runtime::ObjectError::Service(JavaUrlNativeServiceError::Locale(
                "locale not ready"
            ))
        ))
    ));
    assert_eq!(a.java_hash_code().unwrap(), -654381909);
    assert_eq!(a.clone().java_hash_code().unwrap(), -654381909);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let calls = Arc::new(AtomicUsize::new(0));
    let read = calls.clone();
    let world = Arc::new(JavaUrlNativeServices::new(
        Resolver(true),
        ClosedBuiltinHandlers,
        move || {
            read.fetch_add(1, Ordering::SeqCst);
            Err::<String, _>("must not read locale")
        },
        IpLiteralPolicy::Ascii,
    ));
    let a = JavaNativeUrl::construct(Some(string("http://host-a/a")), world).unwrap();
    assert_eq!(a.java_hash_code().unwrap(), 2133921515);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn shared_process_locale_reader_retains_live_generic_and_leaves_categories_lazy() {
    use java_text_case_runtime::locale::Locale;
    use java_text_case_runtime::locale_defaults::Category;
    let properties = java_process_locale::JavaProcessProperties::<JavaString>::new();
    properties.set("user.language".encode_utf16().collect(), string("en"));
    let defaults = properties.locale_defaults().unwrap();
    let read = java_url_shared_locale_reader(defaults.clone());
    let services = JavaUrlNativeServices::new(
        NoResolution,
        ClosedBuiltinHandlers,
        read,
        IpLiteralPolicy::Ascii,
    );
    assert_eq!(
        services.lowercase_default(string("I").units()).unwrap(),
        string("i").units()
    );
    assert!(defaults.category_if_initialized(Category::Format).is_none());
    assert!(
        defaults
            .category_if_initialized(Category::Display)
            .is_none()
    );
    let tr = Locale::from_legacy_parts(&[116, 114], &[], &[], false);
    defaults
        .set_category(Some(Category::Format), Some(tr.clone()))
        .unwrap();
    assert_eq!(
        services.lowercase_default(string("I").units()).unwrap(),
        string("i").units()
    );
    let snapshot = defaults.generic();
    properties
        .clone()
        .locale_defaults()
        .unwrap()
        .set_generic(Some(tr))
        .unwrap();
    drop(properties);
    drop(defaults);
    assert_eq!(snapshot.language(), string("en").units());
    assert_eq!(
        services.lowercase_default(string("I").units()).unwrap(),
        string("ı").units()
    );
}

mod process_probe {
    use super::*;
    use java_net_url_runtime::resolver::{NativeNetworkSnapshot, ResolverError};
    use java_text_case_runtime::locale_defaults::{Category, LocaleDefaults};
    use std::sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    struct Inputs {
        properties: java_process_locale::JavaProcessProperties<JavaString>,
        reads: Mutex<Vec<String>>,
        security: Mutex<std::collections::BTreeMap<String, JavaString>>,
        cache_error: Mutex<Option<ResolverError>>,
        ttl_reads: AtomicUsize,
    }
    impl Inputs {
        fn new() -> Arc<Self> {
            let properties = java_process_locale::JavaProcessProperties::new();
            properties.set("user.language".encode_utf16().collect(), string("en"));
            Arc::new(Self {
                properties,
                reads: Mutex::new(vec![]),
                security: Mutex::new(
                    [
                        ("networkaddress.cache.ttl".into(), string("0")),
                        ("networkaddress.cache.negative.ttl".into(), string("0")),
                    ]
                    .into_iter()
                    .collect(),
                ),
                cache_error: Mutex::new(None),
                ttl_reads: AtomicUsize::new(0),
            })
        }
        fn set(&self, key: &str, value: &str) {
            self.properties
                .set(key.encode_utf16().collect(), string(value));
        }
        fn set_ttls(&self, positive: i32, negative: i32) {
            let mut security = self.security.lock().unwrap();
            security.insert(
                "networkaddress.cache.ttl".into(),
                string(&positive.to_string()),
            );
            security.insert(
                "networkaddress.cache.negative.ttl".into(),
                string(&negative.to_string()),
            );
        }
    }
    impl JavaUrlNativeProcessInputs for Inputs {
        fn system_property(&self, key: &str) -> Result<Option<JavaString>, ResolverError> {
            // This fixture declares a complete finite initial catalogue for
            // these keys. Absence is not inferred for arbitrary property names.
            if ![
                "jdk.net.allowAmbiguousIPAddressLiterals",
                "java.net.preferIPv4Stack",
                "java.net.preferIPv6Addresses",
                "jdk.net.hosts.file",
                "sun.net.inetaddr.ttl",
                "sun.net.inetaddr.negative.ttl",
            ]
            .contains(&key)
            {
                return Err(ResolverError::NativeConfiguration("unproved property"));
            }
            self.reads.lock().unwrap().push(key.to_owned());
            Ok(self.properties.get(&key.encode_utf16().collect::<Vec<_>>()))
        }
        fn generic_defaults(&self) -> Result<Arc<LocaleDefaults>, ResolverError> {
            self.reads.lock().unwrap().push("generic".into());
            self.properties
                .locale_defaults()
                .map_err(|_| ResolverError::NativeConfiguration("Locale"))
        }
        fn security_property(&self, key: &str) -> Result<Option<JavaString>, ResolverError> {
            if key == "networkaddress.cache.ttl" {
                self.ttl_reads.fetch_add(1, Ordering::SeqCst);
            }
            if let Some(error) = self.cache_error.lock().unwrap().clone() {
                return Err(error);
            }
            if ![
                "networkaddress.cache.ttl",
                "networkaddress.cache.negative.ttl",
            ]
            .contains(&key)
            {
                return Err(ResolverError::NativeConfiguration(
                    "unproved Security property",
                ));
            }
            Ok(self.security.lock().unwrap().get(key).cloned())
        }
        fn native_network(&self) -> Result<NativeNetworkSnapshot, ResolverError> {
            self.reads.lock().unwrap().push("libnet".into());
            // Controlled dual-stack physical input, not a claim about the host.
            Ok(NativeNetworkSnapshot {
                ipv4: true,
                ipv6: true,
            })
        }
    }
    fn resolve(world: &JavaUrlClasspathProcess<Inputs>, host: &str) -> Resolution {
        world.services().resolve(string(host).units()).unwrap()
    }
    fn loopback6(value: Resolution) -> bool {
        matches!(
            value,
            Resolution::Address(java_net_url_runtime::Address::V6(_))
        )
    }
    struct Hosts(std::path::PathBuf);
    impl Hosts {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "java2rust-a970-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path(&self, name: &str) -> std::path::PathBuf {
            self.0.join(name)
        }
    }
    impl Drop for Hosts {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn bootstrap_captures_ip_then_generic_without_network_categories_or_ttls() {
        let input = Inputs::new();
        let weak = Arc::downgrade(&input);
        let world = JavaUrlClasspathProcess::bootstrap(input.clone()).unwrap();
        assert_eq!(
            *input.reads.lock().unwrap(),
            ["jdk.net.allowAmbiguousIPAddressLiterals", "generic"]
        );
        let defaults = world.locale_defaults();
        assert!(Arc::ptr_eq(
            &defaults,
            &input.properties.locale_defaults().unwrap()
        ));
        assert!(defaults.category_if_initialized(Category::Format).is_none());
        assert!(
            defaults
                .category_if_initialized(Category::Display)
                .is_none()
        );
        input.set("jdk.net.allowAmbiguousIPAddressLiterals", "true");
        input.set("user.language", "tr");
        let services = world.services();
        assert_eq!(services.ip_policy(), IpLiteralPolicy::Ascii);
        assert_eq!(
            services.lowercase_default(string("I").units()).unwrap(),
            string("i").units()
        );
        let empty = JavaNativeUrl::construct(Some(string("http:")), services.clone()).unwrap();
        let _ = empty.java_hash_code().unwrap();
        let _ =
            JavaNativeUrl::construct(Some(string("http://slot-host/a")), services.clone()).unwrap();
        assert_eq!(input.reads.lock().unwrap().len(), 2);
        assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 0);
        assert!(Arc::ptr_eq(&services, &world.clone().services()));
        let tr =
            java_text_case_runtime::locale::Locale::from_legacy_parts(&[116, 114], &[], &[], false);
        defaults.set_generic(Some(tr)).unwrap();
        drop(input);
        drop(world);
        assert_eq!(
            services.lowercase_default(string("I").units()).unwrap(),
            string("ı").units()
        );
        assert!(weak.upgrade().is_some());
        drop(services);
        drop(empty);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn early_libnet_suppression_and_later_inet_preferences_are_distinct() {
        let early = Inputs::new();
        early.set("java.net.preferIPv4Stack", "TRUE");
        let world = JavaUrlClasspathProcess::bootstrap(early.clone()).unwrap();
        assert!(!world.initialize_native_network().unwrap().ipv6);
        early.set("java.net.preferIPv4Stack", "false");
        early.set("java.net.preferIPv6Addresses", "true");
        assert!(!loopback6(resolve(&world, "")));
        assert_eq!(
            early
                .reads
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.as_str() == "libnet")
                .count(),
            1
        );
        let later = Inputs::new();
        later.set("java.net.preferIPv4Stack", "true");
        let control = JavaUrlClasspathProcess::bootstrap(later.clone()).unwrap();
        // Construction/bootstrap alone does not load libnet or InetAddress.
        later.set("java.net.preferIPv4Stack", "false");
        later.set("java.net.preferIPv6Addresses", "true");
        assert!(loopback6(resolve(&control, "")));
        later.set("java.net.preferIPv6Addresses", "false");
        assert!(loopback6(resolve(&control, "")));
        assert_eq!(early.ttl_reads.load(Ordering::SeqCst), 0);
        assert_eq!(later.ttl_reads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn numeric_use_fixes_hosts_path_but_first_name_completion_captures_both_ttls() {
        for success in [false, true] {
            let files = Hosts::new();
            let a = files.path("a");
            let b = files.path("b");
            std::fs::write(
                &a,
                if success {
                    "127.0.0.11 slot-host\n"
                } else {
                    ""
                },
            )
            .unwrap();
            std::fs::write(&b, "127.0.0.22 slot-host\n").unwrap();
            let input = Inputs::new();
            input.set("jdk.net.hosts.file", a.to_str().unwrap());
            input.set_ttls(-1, -1);
            let world = JavaUrlClasspathProcess::bootstrap(input.clone()).unwrap();
            assert!(matches!(
                resolve(&world, "127.0.0.1"),
                Resolution::Address(_)
            ));
            assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 0);
            // InetAddress retained A at numeric use; TTL remains mutable.
            input.set("jdk.net.hosts.file", b.to_str().unwrap());
            input.set_ttls(0, 0);
            let before = resolve(&world, "slot-host");
            if success {
                assert!(matches!(
                    before,
                    Resolution::Address(java_net_url_runtime::Address::V4([127, 0, 0, 11]))
                ));
            } else {
                assert!(matches!(before, Resolution::UnknownHost));
            }
            assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 1);
            input.set_ttls(-1, -1);
            std::fs::write(&a, "127.0.0.33 slot-host\n").unwrap();
            assert!(matches!(
                resolve(&world, "slot-host"),
                Resolution::Address(java_net_url_runtime::Address::V4([127, 0, 0, 33]))
            ));
            std::fs::write(&a, "127.0.0.44 slot-host\n").unwrap();
            assert!(matches!(
                resolve(&world, "slot-host"),
                Resolution::Address(java_net_url_runtime::Address::V4([127, 0, 0, 44]))
            ));
            assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn missing_configuration_is_a_capability_failure_and_never_a_negative_name() {
        let files = Hosts::new();
        let a = files.path("a");
        std::fs::write(&a, "127.0.0.11 slot-host\n").unwrap();
        let input = Inputs::new();
        input.set("jdk.net.hosts.file", a.to_str().unwrap());
        *input.cache_error.lock().unwrap() = Some(ResolverError::NativeConfiguration(
            "unknown Security policy",
        ));
        let world = JavaUrlClasspathProcess::bootstrap(input.clone()).unwrap();
        for _ in 0..2 {
            assert!(matches!(
                world.services().resolve(string("slot-host").units()),
                Err(JavaUrlNativeServiceError::Resolver(
                    ResolverError::NativeConfiguration("unknown Security policy")
                ))
            ));
        }
        assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 1);
        assert!(matches!(
            resolve(&world, "127.0.0.1"),
            Resolution::Address(_)
        ));
    }
    #[test]
    fn bootstrap_and_native_network_failures_do_not_run_later_phases() {
        struct Missing {
            input: Arc<Inputs>,
            boot: bool,
        }
        impl JavaUrlNativeProcessInputs for Missing {
            fn system_property(&self, key: &str) -> Result<Option<JavaString>, ResolverError> {
                if self.boot {
                    Err(ResolverError::NativeConfiguration(
                        "unproved initial property",
                    ))
                } else {
                    self.input.system_property(key)
                }
            }
            fn generic_defaults(&self) -> Result<Arc<LocaleDefaults>, ResolverError> {
                self.input.generic_defaults()
            }
            fn security_property(&self, key: &str) -> Result<Option<JavaString>, ResolverError> {
                self.input.security_property(key)
            }
            fn native_network(&self) -> Result<NativeNetworkSnapshot, ResolverError> {
                Err(ResolverError::NativeConfiguration(
                    "native networking unavailable",
                ))
            }
        }
        let input = Inputs::new();
        assert!(matches!(
            JavaUrlClasspathProcess::bootstrap(Arc::new(Missing {
                input: input.clone(),
                boot: true
            })),
            Err(ResolverError::NativeConfiguration(
                "unproved initial property"
            ))
        ));
        assert!(input.reads.lock().unwrap().is_empty());
        let world = JavaUrlClasspathProcess::bootstrap(Arc::new(Missing {
            input: input.clone(),
            boot: false,
        }))
        .unwrap();
        for _ in 0..2 {
            assert!(matches!(
                world.services().resolve(string("127.0.0.1").units()),
                Err(JavaUrlNativeServiceError::Resolver(
                    ResolverError::NativeConfiguration("native networking unavailable")
                ))
            ));
        }
        assert_eq!(input.ttl_reads.load(Ordering::SeqCst), 0);
    }
}
