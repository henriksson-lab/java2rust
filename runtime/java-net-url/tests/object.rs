use java_net_url_runtime::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
fn text(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn url(s: &str) -> JavaUrl {
    units(&text(s))
}
fn units(s: &[u16]) -> JavaUrl {
    JavaUrl::construct(Some(s), &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap()
}
fn decode(s: &str) -> Vec<u16> {
    s.split(',')
        .map(|u| u16::from_str_radix(u, 16).unwrap())
        .collect()
}
#[derive(Default)]
struct Services {
    calls: Mutex<Vec<Vec<u16>>>,
    lower_calls: AtomicUsize,
    reply: Mutex<Option<Result<Resolution, &'static str>>>,
    callback: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}
impl HandlerResolver for Services {
    fn lookup(&self, protocol: &[u16]) -> HandlerSelection {
        ClosedBuiltinHandlers.lookup(protocol)
    }
}
impl UrlServices for Services {
    type Error = &'static str;
    fn resolve(&self, host: &[u16]) -> Result<Resolution, Self::Error> {
        self.calls.lock().unwrap().push(host.to_vec());
        let callback = self.callback.lock().unwrap().take();
        if let Some(callback) = callback {
            callback();
        }
        if let Some(reply) = self.reply.lock().unwrap().clone() {
            return reply;
        }
        let host = String::from_utf16(host).map_err(|_| "unproved UTF16 resolution")?;
        // Exact bounded hosts-file/native numeric world used by the original
        // observer; no inference about arbitrary Java/OS resolution is made.
        let addr = match host.as_str() {
            "localhost" | "host-a" | "host-b" => Some(Address::V4([127, 0, 0, 1])),
            "host-c" => Some(Address::V4([127, 0, 0, 2])),
            "HOST-A" | "ABSENT-HOST" | "absent-host" | "another-absent" => None,
            _ => {
                let host = host
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .unwrap_or(&host);
                match host.parse::<std::net::IpAddr>() {
                    Ok(std::net::IpAddr::V4(ip)) => Some(Address::V4(ip.octets())),
                    Ok(std::net::IpAddr::V6(ip)) => Some(Address::V6(ip.octets())),
                    Err(_) => return Err("unproved resolver input"),
                }
            }
        };
        Ok(addr.map_or(Resolution::UnknownHost, Resolution::Address))
    }
    fn equals_ignore_case(&self, a: &[u16], b: &[u16]) -> Result<bool, Self::Error> {
        if !a.iter().chain(b).all(|&u| u < 128) {
            return Err("non-ASCII case service not admitted in this test world");
        }
        Ok(a.iter()
            .map(|&u| (u as u8).to_ascii_lowercase())
            .eq(b.iter().map(|&u| (u as u8).to_ascii_lowercase())))
    }
    fn lowercase_default(&self, s: &[u16]) -> Result<Vec<u16>, Self::Error> {
        self.lower_calls.fetch_add(1, Ordering::SeqCst);
        if !s.iter().all(|&u| u < 128) {
            return Err("non-ASCII lowercase not admitted in this test world");
        }
        Ok(s.iter()
            .map(|&u| u16::from((u as u8).to_ascii_lowercase()))
            .collect())
    }
    fn ip_policy(&self) -> IpLiteralPolicy {
        IpLiteralPolicy::Ascii
    }
}
fn observe<T: ToString>(result: Result<T, ObjectError<&str>>) -> String {
    match result {
        Ok(v) => v.to_string(),
        Err(ObjectError::NullJarFile(site)) => format!(
            "ERROR:java.lang.NullPointerException:{}",
            String::from_utf16(&site.message()).unwrap()
        ),
        Err(e) => panic!("unexpected capability failure {e:?}"),
    }
}
#[test]
fn original_handler_operations_match_bounded_native_cases() {
    let expected: Vec<_> = include_str!("fixtures/object-expected.tsv")
        .lines()
        .collect();
    let inputs: Vec<_> = include_str!("fixtures/object-inputs.tsv").lines().collect();
    assert_eq!(inputs.len(), 32);
    assert_eq!(expected.len(), inputs.len());
    for (line, expected) in inputs.into_iter().zip(expected) {
        let row: Vec<_> = line.split('\t').collect();
        let left = units(&decode(row[1]));
        let right = units(&decode(row[2]));
        let s = Services::default();
        let actual = [
            row[0].into(),
            observe(left.java_equals(Some(&right), &s)),
            observe(left.java_same_file(&right, &s)),
            observe(left.java_hash_code(&s)),
            observe(right.java_hash_code(&s)),
            observe(left.java_equals(Some(&left), &s)),
            observe(left.java_equals(None, &s)),
        ]
        .join("\t");
        assert_eq!(actual, expected, "{}", row[0]);
    }
}
#[test]
fn successful_address_is_retained_across_aliases_and_resolver_changes() {
    let s = Services::default();
    let a = url("http://host-a/a");
    let b = a.clone();
    let first = a.host_address(&s).unwrap().unwrap();
    *s.reply.lock().unwrap() = Some(Err("resolver unavailable"));
    let next = b.host_address(&s).unwrap().unwrap();
    assert!(Arc::ptr_eq(&first, &next));
    assert_eq!(s.calls.lock().unwrap().len(), 1);
}
#[test]
fn only_proved_lookup_failures_allow_retry_and_no_negative_url_cache() {
    for failure in [Resolution::UnknownHost, Resolution::SecurityDenied] {
        let s = Services::default();
        let a = url("http://host-a/a");
        *s.reply.lock().unwrap() = Some(Ok(failure));
        assert!(a.host_address(&s).unwrap().is_none());
        *s.reply.lock().unwrap() = None;
        assert!(a.host_address(&s).unwrap().is_some());
        assert_eq!(s.calls.lock().unwrap().len(), 2);
    }
}
#[test]
fn capability_failure_never_becomes_text_fallback_or_a_cached_hash() {
    let s = Services::default();
    let a = url("http://host-a/a");
    *s.reply.lock().unwrap() = Some(Err("unproved DNS"));
    assert!(matches!(
        a.java_hash_code(&s),
        Err(ObjectError::Service("unproved DNS"))
    ));
    assert_eq!(s.lower_calls.load(Ordering::SeqCst), 0);
    *s.reply.lock().unwrap() = None;
    assert_eq!(a.java_hash_code(&s).unwrap(), 2133921515);
}
#[test]
fn completed_fallback_hash_caches_while_address_can_later_resolve() {
    let s = Services::default();
    let a = url("http://host-a/a");
    *s.reply.lock().unwrap() = Some(Ok(Resolution::UnknownHost));
    let hash = a.java_hash_code(&s).unwrap();
    *s.reply.lock().unwrap() = None;
    assert!(a.host_address(&s).unwrap().is_some());
    assert_eq!(a.java_hash_code(&s).unwrap(), hash);
    assert_eq!(s.lower_calls.load(Ordering::SeqCst), 1);
}
fn string_hash(s: &[u16]) -> u32 {
    s.iter()
        .fold(0u32, |h, &u| h.wrapping_mul(31).wrapping_add(u as u32))
}
#[test]
fn minus_one_hash_is_recomputed_instead_of_becoming_a_cache_hit() {
    let s = Services::default();
    let mut input = text("http:/a#");
    let base = string_hash(&text("http"))
        .wrapping_add(string_hash(&text("/a")))
        .wrapping_add(80);
    let mut fragment = vec![0x100; 7];
    fragment.push(b'Z' as u16);
    let target = u32::MAX.wrapping_sub(base);
    let mut digits = target
        .wrapping_sub(string_hash(&fragment))
        .wrapping_mul(3186588639);
    for i in (0..7).rev() {
        fragment[i] += (digits % 31) as u16;
        digits /= 31;
    }
    assert_eq!(digits, 0);
    assert_eq!(base.wrapping_add(string_hash(&fragment)), u32::MAX);
    input.extend(fragment);
    let a = units(&input);
    assert_eq!(a.java_hash_code(&s).unwrap(), -1);
    assert_eq!(a.java_hash_code(&s).unwrap(), -1);
    assert_eq!(s.lower_calls.load(Ordering::SeqCst), 2);
}
#[test]
fn gates_and_file_localhost_shortcut_skip_resolution_but_identity_does_not() {
    let s = Services::default();
    let a = url("http://host-a/a#f");
    for other in [
        "http://host-a/a#g",
        "http://host-a/b#f",
        "http://host-a:81/a#f",
        "https://host-a/a#f",
    ] {
        assert!(!a.java_equals(Some(&url(other)), &s).unwrap());
    }
    assert!(s.calls.lock().unwrap().is_empty());
    assert!(
        url("file:/a")
            .java_equals(Some(&url("file://localhost/a")), &s)
            .unwrap()
    );
    assert!(s.calls.lock().unwrap().is_empty());
    assert!(a.java_equals(Some(&a), &s).unwrap());
    assert_eq!(s.calls.lock().unwrap().len(), 1);
}
#[test]
fn reentrant_resolution_preserves_inner_success_when_outer_lookup_fails() {
    let s = Arc::new(Services::default());
    let a = url("http://host-a/a");
    let callback_s = s.clone();
    let callback_a = a.clone();
    *s.callback.lock().unwrap() = Some(Box::new(move || {
        assert!(callback_a.host_address(&*callback_s).unwrap().is_some());
        *callback_s.reply.lock().unwrap() = Some(Ok(Resolution::UnknownHost));
    }));
    assert!(a.host_address(&*s).unwrap().is_none());
    assert!(a.host_address(&*s).unwrap().is_some());
    assert_eq!(s.calls.lock().unwrap().len(), 2);
}
#[test]
fn logical_monitor_reenters_releases_on_unwind_and_excludes_other_threads() {
    let a = url("http:/a");
    let b = a.clone();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let worker = a.synchronized(|| {
        a.synchronized(|| assert!(a.same_reference(&b)));
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            b.synchronized(|| entered_tx.send(()).unwrap());
        });
        started_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        assert!(matches!(
            entered_rx.recv_timeout(std::time::Duration::from_millis(25)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        worker
    });
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    worker.join().unwrap();
    assert!(std::panic::catch_unwind(|| a.synchronized(|| panic!("release"))).is_err());
    a.synchronized(|| ());
}
#[test]
fn ipv4_and_signed_byte_ipv6_hashes_use_java_arithmetic() {
    assert_eq!(Address::V4([255, 254, 253, 252]).java_hash(), -66052);
    assert_eq!(Address::V6([0xff; 16]).java_hash(), -67372036);
    assert_ne!(
        Address::V4([0, 0, 0, 1]),
        Address::V6([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1])
    );
}

#[test]
fn reentrant_successful_outer_address_overwrites_inner_cache() {
    let s = Arc::new(Services::default());
    let a = url("http://host-a/a");
    let callback_s = s.clone();
    let callback_a = a.clone();
    *s.callback.lock().unwrap() = Some(Box::new(move || {
        assert_eq!(
            *callback_a.host_address(&*callback_s).unwrap().unwrap(),
            Address::V4([127, 0, 0, 1])
        );
        *callback_s.reply.lock().unwrap() =
            Some(Ok(Resolution::Address(Address::V4([127, 0, 0, 2]))));
    }));
    let outer = a.host_address(&*s).unwrap().unwrap();
    assert_eq!(*outer, Address::V4([127, 0, 0, 2]));
    assert!(Arc::ptr_eq(&outer, &a.host_address(&*s).unwrap().unwrap()));
    assert_eq!(s.calls.lock().unwrap().len(), 2);
}
#[test]
fn reentrant_inner_hash_survives_outer_failure_and_outer_success_wins() {
    for failure in [false, true] {
        let s = Arc::new(Services::default());
        let a = url("http://host-a/a");
        let callback_s = s.clone();
        let callback_a = a.clone();
        *s.callback.lock().unwrap() = Some(Box::new(move || {
            *callback_s.reply.lock().unwrap() = Some(Ok(Resolution::UnknownHost));
            let inner = callback_a.java_hash_code(&*callback_s).unwrap();
            assert_ne!(inner, 2133921515);
            *callback_s.reply.lock().unwrap() = Some(if failure {
                Err("outer failed")
            } else {
                Ok(Resolution::Address(Address::V4([127, 0, 0, 1])))
            });
        }));
        let outer = a.java_hash_code(&*s);
        let retained = a.java_hash_code(&*s).unwrap();
        if failure {
            assert!(matches!(outer, Err(ObjectError::Service("outer failed"))));
            assert_ne!(retained, 2133921515);
        } else {
            assert_eq!(outer.unwrap(), 2133921515);
            assert_eq!(retained, 2133921515);
        }
        assert_eq!(s.calls.lock().unwrap().len(), 2);
    }
}
#[test]
fn resolver_callback_excludes_other_hashers_and_releases_monitor_after_panic() {
    let s = Arc::new(Services::default());
    let a = url("http://host-a/a");
    let (callback_tx, callback_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    *s.callback.lock().unwrap() = Some(Box::new(move || {
        callback_tx.send(()).unwrap();
        release_rx.lock().unwrap().recv().unwrap();
    }));
    let worker_a = a.clone();
    let worker_s = s.clone();
    let first = std::thread::spawn(move || worker_a.java_hash_code(&*worker_s).unwrap());
    callback_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    let worker_a = a.clone();
    let worker_s = s.clone();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let second = std::thread::spawn(move || {
        done_tx
            .send(worker_a.java_hash_code(&*worker_s).unwrap())
            .unwrap();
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
    assert_eq!(s.calls.lock().unwrap().len(), 1);
    let a = url("http://host-a/a");
    *s.callback.lock().unwrap() = Some(Box::new(|| panic!("callback panic")));
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.host_address(&*s))).is_err()
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        tx.send(a.java_hash_code(&*s).unwrap()).unwrap();
    });
    assert_eq!(
        rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(),
        2133921515
    );
    worker.join().unwrap();
}
#[test]
fn ftp_user_gate_is_after_resolution_and_failed_self_equality_retries_twice() {
    let s = Services::default();
    assert!(
        !url("ftp://u@host-a/a")
            .java_equals(Some(&url("ftp://v@host-b/a")), &s)
            .unwrap()
    );
    assert_eq!(
        *s.calls.lock().unwrap(),
        vec![text("host-a"), text("host-b")]
    );
    let s = Services::default();
    *s.reply.lock().unwrap() = Some(Ok(Resolution::UnknownHost));
    let a = url("http://host-a/a");
    assert!(a.java_equals(Some(&a), &s).unwrap());
    assert_eq!(s.calls.lock().unwrap().len(), 2);
}
#[test]
fn jar_reconstruction_catches_only_malformed_and_entry_gate_skips_selection() {
    struct World {
        s: Services,
        selection: HandlerSelection,
        lookups: AtomicUsize,
    }
    impl HandlerResolver for World {
        fn lookup(&self, _: &[u16]) -> HandlerSelection {
            self.lookups.fetch_add(1, Ordering::SeqCst);
            self.selection.clone()
        }
    }
    impl UrlServices for World {
        type Error = &'static str;
        fn resolve(&self, h: &[u16]) -> Result<Resolution, Self::Error> {
            self.s.resolve(h)
        }
        fn equals_ignore_case(&self, a: &[u16], b: &[u16]) -> Result<bool, Self::Error> {
            self.s.equals_ignore_case(a, b)
        }
        fn lowercase_default(&self, a: &[u16]) -> Result<Text, Self::Error> {
            self.s.lowercase_default(a)
        }
        fn ip_policy(&self) -> IpLiteralPolicy {
            IpLiteralPolicy::Ascii
        }
    }
    let a = url("jar:file:/a.jar!/x");
    let b = url("jar:file:/a.jar!/y");
    for selection in [
        HandlerSelection::Missing,
        HandlerSelection::Unproved,
        HandlerSelection::UntranslatedJava {
            binary_name: text("LaterHandler"),
        },
    ] {
        let w = World {
            s: Services::default(),
            selection,
            lookups: AtomicUsize::new(0),
        };
        assert!(!a.java_same_file(&b, &w).unwrap());
        assert_eq!(w.lookups.load(Ordering::SeqCst), 0);
        let result = a.java_same_file(&a, &w);
        if matches!(w.selection, HandlerSelection::Missing) {
            assert!(result.unwrap());
            assert!(a.java_hash_code(&w).is_ok());
        } else {
            assert!(matches!(result, Err(ObjectError::Construction(_))));
            // Fresh URL avoids the successful hash cache from another world.
            assert!(matches!(
                url("jar:file:/a.jar!/x").java_hash_code(&w),
                Err(ObjectError::Construction(_))
            ));
        }
    }
}
