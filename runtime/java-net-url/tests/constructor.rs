use java_net_url_runtime::{
    CauseKind, ClosedBuiltinHandlers, HandlerResolver, HandlerSelection, IpLiteralPolicy, JavaUrl,
    UrlError,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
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
fn encode(s: Option<&[u16]>) -> String {
    match s {
        None => "NULL".into(),
        Some([]) => "-".into(),
        Some(s) => s
            .iter()
            .map(|u| format!("{u:04x}"))
            .collect::<Vec<_>>()
            .join(","),
    }
}
fn observe(id: &str, input: Option<&[u16]>, policy: IpLiteralPolicy) -> String {
    let fields = match JavaUrl::construct(input, &ClosedBuiltinHandlers, policy) {
        Ok(url) => {
            let p = url.parts();
            let file = p.file();
            let external = p.external_form();
            vec![
                id.into(),
                "OK".into(),
                encode(Some(p.protocol())),
                encode(p.authority()),
                encode(p.user_info()),
                encode(Some(p.host())),
                p.port().to_string(),
                p.default_port().to_string(),
                encode(p.path()),
                encode(p.query()),
                encode(p.fragment()),
                encode(file.as_deref()),
                encode(Some(&external)),
            ]
        }
        Err(UrlError::Malformed(error)) => vec![
            id.into(),
            "ERROR".into(),
            "java.net.MalformedURLException".into(),
            encode(Some(error.message())),
            error
                .cause()
                .map_or("NULL", |c| c.kind().class_name())
                .into(),
            encode(error.cause().map(|c| c.message())),
        ],
        Err(other) => panic!("a measured builtin profile must resolve its handler: {other:?}"),
    };
    fields.join("\t")
}
#[test]
fn all_original_constructor_observations_match_lossless_native_fields_and_errors() {
    let inputs = include_str!("fixtures/absolute-inputs.tsv");
    for (expected, policy) in [
        (
            include_str!("fixtures/absolute-expected.tsv"),
            IpLiteralPolicy::Ascii,
        ),
        (
            include_str!("fixtures/absolute-ambiguous-expected.tsv"),
            IpLiteralPolicy::JavaCharacter,
        ),
    ] {
        let inputs = inputs
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .collect::<Vec<_>>();
        let expected = expected.lines().collect::<Vec<_>>();
        assert_eq!(inputs.len(), 201);
        assert_eq!(expected.len(), inputs.len());
        let mut mismatches = Vec::new();
        for (input, expected) in inputs.into_iter().zip(expected) {
            let (id, value) = input.split_once('\t').unwrap();
            let units = decode(value);
            assert_eq!(id, expected.split('\t').next().unwrap());
            let actual = observe(id, units.as_deref(), policy);
            if actual != expected {
                mismatches.push(format!("{id}:\nexpected {expected}\nactual   {actual}"));
            }
        }
        assert!(
            mismatches.is_empty(),
            "{} mismatches:\n{}",
            mismatches.len(),
            mismatches.join("\n")
        );
    }
}
#[test]
fn fresh_constructions_and_retained_aliases_have_real_allocation_identity() {
    let input = text("http://127.0.0.1/a");
    let a =
        JavaUrl::construct(Some(&input), &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap();
    let b =
        JavaUrl::construct(Some(&input), &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap();
    let alias = a.clone();
    let identity = a.reference_identity();
    assert!(!a.same_reference(&b));
    assert_ne!(a.reference_identity(), b.reference_identity());
    assert!(a.same_reference(&alias));
    drop(a);
    assert_eq!(alias.reference_identity(), identity);
    let retained = std::thread::spawn(move || alias).join().unwrap();
    assert_eq!(retained.reference_identity(), identity);
    assert_eq!(retained.parts().external_form(), input);
}
#[test]
fn nullable_input_keeps_the_wrapped_cause_and_retained_error_identity() {
    let error =
        JavaUrl::construct(None, &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap_err();
    let clone = error.clone();
    let (UrlError::Malformed(error), UrlError::Malformed(clone)) = (error, clone) else {
        panic!("expected a Java malformed exception")
    };
    assert!(Arc::ptr_eq(&error, &clone));
    assert!(Arc::ptr_eq(error.cause().unwrap(), clone.cause().unwrap()));
    assert_eq!(error.cause().unwrap().kind(), CauseKind::NullPointer);
    assert_eq!(error.message(), error.cause().unwrap().message());
}
struct Unproved;
impl HandlerResolver for Unproved {
    fn lookup(&self, _: &[u16]) -> HandlerSelection {
        HandlerSelection::Unproved
    }
}
struct Untranslated;
impl HandlerResolver for Untranslated {
    fn lookup(&self, _: &[u16]) -> HandlerSelection {
        HandlerSelection::UntranslatedJava {
            binary_name: text("plugins.LaterHandler"),
        }
    }
}
#[test]
fn absent_executable_handler_proofs_do_not_fabricate_java_unknown_protocol() {
    let input = text("custom:/a");
    assert!(matches!(
        JavaUrl::construct(Some(&input), &Unproved, IpLiteralPolicy::Ascii),
        Err(UrlError::HandlerSelectionUnproved { .. })
    ));
    assert!(matches!(
        JavaUrl::construct(Some(&input), &Untranslated, IpLiteralPolicy::Ascii),
        Err(UrlError::UntranslatedJavaHandler { .. })
    ));
    struct OuterOnly;
    impl HandlerResolver for OuterOnly {
        fn lookup(&self, p: &[u16]) -> HandlerSelection {
            if p == text("jar") {
                HandlerSelection::Builtin(java_net_url_runtime::BuiltinHandler::Jar)
            } else {
                HandlerSelection::Unproved
            }
        }
    }
    let input = text("jar:custom:/a!/b");
    assert!(matches!(
        JavaUrl::construct(Some(&input), &OuterOnly, IpLiteralPolicy::Ascii),
        Err(UrlError::HandlerSelectionUnproved { .. })
    ));
}
struct Counted(AtomicUsize);
impl HandlerResolver for Counted {
    fn lookup(&self, p: &[u16]) -> HandlerSelection {
        self.0.fetch_add(1, Ordering::Relaxed);
        ClosedBuiltinHandlers.lookup(p)
    }
}
#[test]
fn a_constructor_selects_its_handler_once_and_does_not_publish_a_failed_owner() {
    let registry = Counted(AtomicUsize::new(0));
    let input = text("http://host:bad/a");
    assert!(JavaUrl::construct(Some(&input), &registry, IpLiteralPolicy::Ascii).is_err());
    assert_eq!(registry.0.load(Ordering::Relaxed), 1);
    let input = text("http://host:80/a");
    let _owner = JavaUrl::construct(Some(&input), &registry, IpLiteralPolicy::Ascii).unwrap();
    assert_eq!(registry.0.load(Ordering::Relaxed), 2);
}
#[test]
fn java_character_ip_policy_is_explicit_and_never_replaces_port_character_digits() {
    let input = text("http://[１２::1]/a");
    assert!(
        JavaUrl::construct(Some(&input), &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).is_err()
    );
    assert!(
        JavaUrl::construct(
            Some(&input),
            &ClosedBuiltinHandlers,
            IpLiteralPolicy::JavaCharacter
        )
        .is_ok()
    );
    let input = text("http://host:٠٨٠/a");
    for policy in [IpLiteralPolicy::Ascii, IpLiteralPolicy::JavaCharacter] {
        assert_eq!(
            JavaUrl::construct(Some(&input), &ClosedBuiltinHandlers, policy)
                .unwrap()
                .parts()
                .port(),
            80
        );
    }
}

#[test]
fn escaping_callbacks_retain_the_owner_after_input_and_resolver_are_dropped() {
    fn make() -> impl Fn() -> JavaUrl {
        let mut input = text("http://host/a?query#fragment");
        let registry = Counted(AtomicUsize::new(0));
        let owner = JavaUrl::construct(Some(&input), &registry, IpLiteralPolicy::Ascii).unwrap();
        input.fill(0);
        move || owner.clone()
    }
    let callback = make();
    let a = callback();
    let b = callback();
    assert!(a.same_reference(&b));
    assert_eq!(
        a.parts().external_form(),
        text("http://host/a?query#fragment")
    );
    let threaded = std::thread::spawn(move || a).join().unwrap();
    assert!(threaded.same_reference(&b));
}
#[test]
fn independent_failures_do_not_share_exception_or_cause_identity() {
    let a = JavaUrl::construct(None, &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap_err();
    let b = JavaUrl::construct(None, &ClosedBuiltinHandlers, IpLiteralPolicy::Ascii).unwrap_err();
    let (UrlError::Malformed(a), UrlError::Malformed(b)) = (a, b) else {
        panic!("expected malformed")
    };
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(!Arc::ptr_eq(a.cause().unwrap(), b.cause().unwrap()));
}
#[test]
fn absent_and_empty_components_are_not_collapsed() {
    let inputs = ["http:/a", "http:///a", "http:/a?#", "url:jar:#f"];
    let urls = inputs.map(|s| {
        JavaUrl::construct(
            Some(&text(s)),
            &ClosedBuiltinHandlers,
            IpLiteralPolicy::Ascii,
        )
        .unwrap()
    });
    assert_eq!(urls[0].parts().authority(), None);
    assert_eq!(urls[1].parts().authority(), Some(&[][..]));
    assert_eq!(urls[0].parts().query(), None);
    assert_eq!(urls[2].parts().query(), Some(&[][..]));
    assert_eq!(urls[0].parts().fragment(), None);
    assert_eq!(urls[2].parts().fragment(), Some(&[][..]));
    assert_eq!(urls[3].parts().path(), None);
    assert_eq!(urls[3].parts().file(), None);
    assert_eq!(urls[3].parts().external_form(), text("jar:#f"));
}

#[test]
fn parser_string_nodes_preserve_original_getter_alias_topology() {
    use java_net_url_runtime::StringField::*;
    let inputs = include_str!("fixtures/absolute-inputs.tsv")
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect::<Vec<_>>();
    let expected = include_str!("fixtures/getter-identities.tsv")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(inputs.len(), 201);
    assert_eq!(expected.len(), inputs.len());
    let fields = [
        Protocol, Authority, UserInfo, Host, Path, Query, Fragment, File,
    ];
    for (input, expected) in inputs.into_iter().zip(expected) {
        let (id, encoded) = input.split_once('\t').unwrap();
        let value = decode(encoded);
        let expected = expected.split('\t').collect::<Vec<_>>();
        assert_eq!(expected[0], id);
        match JavaUrl::construct(
            value.as_deref(),
            &ClosedBuiltinHandlers,
            IpLiteralPolicy::Ascii,
        ) {
            Err(UrlError::Malformed(_)) => assert_eq!(expected, [id, "ERROR"]),
            Err(other) => panic!("unexpected capability failure: {other:?}"),
            Ok(first) => {
                assert_eq!(expected.len(), 8);
                let second = JavaUrl::construct(
                    value.as_deref(),
                    &ClosedBuiltinHandlers,
                    IpLiteralPolicy::Ascii,
                )
                .unwrap();
                let p = first.parts();
                let mut repeated = String::new();
                let mut shared = String::new();
                let mut empty = String::new();
                for (i, &field) in fields.iter().enumerate() {
                    let a = p.stored_text(field);
                    let b = p.stored_text(field);
                    repeated.push(
                        if match (a, b) {
                            (None, None) => true,
                            (Some(a), Some(b)) => a.same_node(b),
                            _ => false,
                        } {
                            '1'
                        } else {
                            '0'
                        },
                    );
                    empty.push(if a.is_some_and(|a| a.is_empty_literal()) {
                        '1'
                    } else {
                        '0'
                    });
                    for (j, &other) in fields.iter().enumerate().skip(i + 1) {
                        if let (Some(a), Some(b)) = (a, p.stored_text(other))
                            && a.same_node(b)
                        {
                            shared.push_str(&format!("{i}={j},"));
                        }
                    }
                }
                let protocol_same = p
                    .stored_text(Protocol)
                    .unwrap()
                    .same_node(second.parts().stored_text(Protocol).unwrap());
                let external_fresh = !p.external_form_text().same_node(&p.external_form_text());
                let actual = [
                    id.to_string(),
                    "OK".to_string(),
                    repeated,
                    shared,
                    empty,
                    protocol_same.to_string(),
                    external_fresh.to_string(),
                ];
                // Column8 is original external-form vs input-JavaString identity.
                // The JavaString argument/header bridge is not part of this core;
                // compare every field-node contract it actually supplies.
                assert_eq!(actual.join("\t"), expected[..7].join("\t"), "{id}");
            }
        }
    }
}
