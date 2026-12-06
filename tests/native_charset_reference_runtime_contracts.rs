#[path = "common/mod.rs"]
mod common;

#[test]
fn native_charset_reference_foundation_retains_terminal_owners_and_name_contracts() {
    // Independent runtime providers test the carrier foundation. No SOURCE
    // Charset is translated, no factory/coder implementation is granted, and
    // class-name forwarding here is not executable class-loading evidence.
    let inventory = r#"import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
class CharsetReferenceInventory {
    static boolean sameName(String left, String right) { return left == right; }
    static String name(Charset value) { return value.name(); }
    static Class<?> type(Charset value) { return value.getClass(); }
    static byte[] bytes() { return "0080ff".getBytes(StandardCharsets.UTF_8); }
    static boolean nullClass() {
        try { Charset value = null; value.getClass(); return false; }
        catch (NullPointerException expected) { return true; }
    }
}"#;
    let harness = r#"use translated::*;
mod charset_reference_foundation {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    trait CheckedBool { fn checked(self) -> bool; }
    impl CheckedBool for bool { fn checked(self) -> bool { self } }
    impl<E: std::fmt::Debug> CheckedBool for Result<bool, E> {
        fn checked(self) -> bool { self.unwrap() }
    }
    trait CheckedBytes { fn checked_bytes(self) -> Vec<i8>; }
    impl CheckedBytes for Vec<i8> { fn checked_bytes(self) -> Vec<i8> { self } }
    impl CheckedBytes for Arc<Mutex<Vec<i8>>> {
        fn checked_bytes(self) -> Vec<i8> { self.lock().unwrap().clone() }
    }
    impl<V: CheckedBytes, E: std::fmt::Debug> CheckedBytes for Result<V, E> {
        fn checked_bytes(self) -> Vec<i8> { self.unwrap().checked_bytes() }
    }
    struct State { name: JavaString, marker: i32 }
    #[derive(Clone)]
    struct LocalOwner(Rc<RefCell<State>>);
    #[derive(Clone)]
    struct SyncOwner(Arc<Mutex<State>>);
    trait Owner: JavaReferenceIdentity + Clone + 'static {
        fn name(&self) -> JavaString;
        fn marker(&self) -> i32;
        fn set_marker(&self, value: i32);
    }
    impl JavaReferenceIdentity for LocalOwner {
        fn java_reference_identity(&self) -> *const () { Rc::as_ptr(&self.0).cast() }
    }
    impl JavaReferenceIdentity for SyncOwner {
        fn java_reference_identity(&self) -> *const () { Arc::as_ptr(&self.0).cast() }
    }
    impl Owner for LocalOwner {
        fn name(&self) -> JavaString { self.0.borrow().name.clone() }
        fn marker(&self) -> i32 { self.0.borrow().marker }
        fn set_marker(&self, value: i32) { self.0.borrow_mut().marker = value; }
    }
    impl Owner for SyncOwner {
        fn name(&self) -> JavaString { self.0.lock().unwrap().name.clone() }
        fn marker(&self) -> i32 { self.0.lock().unwrap().marker }
        fn set_marker(&self, value: i32) { self.0.lock().unwrap().marker = value; }
    }
    #[derive(Clone)]
    struct Provider<O>(O);
    impl<O: Owner> JavaReferenceIdentity for Provider<O> {
        fn java_reference_identity(&self) -> *const () { self.0.java_reference_identity() }
    }
    impl<O: Owner> JavaCharsetAccess for Provider<O> {
        fn charset_name(&self) -> JavaString { self.0.name() }
        fn charset_class(&self) -> JavaClass<()> { JavaClass::literal("fixture.ScriptedCharset") }
        fn charset_original_reference(&self) -> Box<dyn std::any::Any> {
            Box::new(self.0.clone())
        }
        fn charset_original_reference_borrow(&self) -> &dyn std::any::Any { &self.0 }
    }

    const LOCAL_UTF8: JavaLocalCharset = JavaLocalCharset::from_builtin(StandardCharsets::UTF_8);
    const SYNC_UTF8: JavaSyncCharset = JavaSyncCharset::from_builtin(StandardCharsets::UTF_8);
    static STATIC_CHARSET: Mutex<Option<JavaSyncCharset>> = Mutex::new(Some(SYNC_UTF8));

    fn hash<T: std::hash::Hash>(value: &T) -> u64 {
        use std::hash::Hasher;
        let mut state = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut state);
        state.finish()
    }
    fn send_sync<T: Send + Sync>() {}

    fn local_lifetime() {
        let owner = LocalOwner(Rc::new(RefCell::new(State { name: JavaString::fresh("x-local"), marker: 1 })));
        let weak = Rc::downgrade(&owner.0);
        let identity = owner.java_reference_identity();
        let view = JavaLocalCharset::from_source(Provider(owner.clone()));
        let borrowed = view.charset_original_reference_borrow();
        assert!(borrowed.downcast_ref::<JavaLocalCharset>().is_none());
        assert!(borrowed.downcast_ref::<Provider<LocalOwner>>().is_none());
        let terminal = borrowed.downcast_ref::<LocalOwner>().unwrap();
        assert_eq!(terminal.java_reference_identity(), identity);
        terminal.set_marker(7);
        assert_eq!(owner.marker(), 7);
        let original = view.charset_original_reference().downcast::<LocalOwner>().unwrap();
        original.set_marker(9);
        assert_eq!(owner.marker(), 9);
        assert_eq!(view.charset_class().get_name(), "fixture.ScriptedCharset");
        let later = view.clone();
        drop(original);
        drop(owner);
        drop(view);
        assert!(weak.upgrade().is_some(), "escaped local view owns the original header");
        assert_eq!(later.java_reference_identity(), identity);
        assert_eq!(later.charset_original_reference_borrow().downcast_ref::<LocalOwner>().unwrap().marker(), 9);
        drop(later);
        assert!(weak.upgrade().is_none(), "dropping the final view releases its owner");
    }

    fn synchronized_lifetime() {
        let owner = SyncOwner(Arc::new(Mutex::new(State { name: JavaString::fresh("x-sync"), marker: 2 })));
        let weak = Arc::downgrade(&owner.0);
        let identity = owner.java_reference_identity();
        let view = JavaSyncCharset::from_source(Provider(owner.clone()));
        let local = JavaLocalCharset::from(view.clone());
        assert_eq!(view.java_reference_identity(), identity);
        assert_eq!(local.java_reference_identity(), identity);
        assert_eq!(local.charset_original_reference_borrow().downcast_ref::<SyncOwner>().unwrap().java_reference_identity(), identity);
        assert!(local.charset_original_reference_borrow().downcast_ref::<JavaSyncCharset>().is_none());
        let worker = view.clone();
        std::thread::spawn(move || {
            worker.charset_original_reference_borrow().downcast_ref::<SyncOwner>().unwrap().set_marker(13);
        }).join().unwrap();
        assert_eq!(owner.marker(), 13);
        drop(view);
        drop(owner);
        assert!(weak.upgrade().is_some(), "local operation view retains the synchronized owner");
        assert_eq!(local.charset_original_reference_borrow().downcast_ref::<SyncOwner>().unwrap().marker(), 13);
        drop(local);
        assert!(weak.upgrade().is_none());
    }

    fn names_and_identity() {
        let first = JavaString::fresh("UTF-8");
        let second = JavaString::fresh("UTF-8");
        assert!(!first.java_identity_eq(&second));
        let left = JavaLocalCharset::from_source(Provider(LocalOwner(Rc::new(RefCell::new(State { name: first.clone(), marker: 0 })))));
        let right = JavaSyncCharset::from_source(Provider(SyncOwner(Arc::new(Mutex::new(State { name: second.clone(), marker: 0 })))));
        assert!(left.name().java_identity_eq(&first));
        assert!(left.to_string().java_identity_eq(&first));
        assert!(right.name().java_identity_eq(&second));
        assert!(!left.name().java_identity_eq(&right.name()));
        assert!(left.java_equals(&right) && right.java_equals(&left));
        assert!(!left.java_identity_eq(&right));
        assert!(left.java_equals(&StandardCharsets::UTF_8));
        assert!(!left.java_identity_eq(&StandardCharsets::UTF_8));
        assert!(left.builtin_descriptor().is_none() && right.builtin_descriptor().is_none());
        assert_eq!(left.java_hash(), first.java_hash());
        assert_eq!(left.java_hash(), right.java_hash());
        assert_eq!(left.java_hash(), StandardCharsets::UTF_8.java_object_hash_code());
        assert_eq!(hash(&left), hash(&JavaLocalCharset::from(right.clone())));
        assert_eq!(left, left.clone());
        assert_eq!(right, right.clone());

        let lower_name = JavaString::fresh("utf-8");
        let lower = JavaLocalCharset::from_source(Provider(LocalOwner(Rc::new(RefCell::new(State { name: lower_name.clone(), marker: 0 })))));
        assert!(!lower.java_equals(&left), "SOURCE canonical names are not lookup aliases");
        assert!(!lower.java_equals(&StandardCharsets::UTF_8));
        assert_eq!(lower.java_hash(), lower_name.java_hash());
        assert!(lower.builtin_descriptor().is_none());

        let local_builtin = LOCAL_UTF8;
        let sync_builtin = STATIC_CHARSET.lock().unwrap().as_ref().unwrap().clone();
        assert!(local_builtin.java_identity_eq(&StandardCharsets::UTF_8));
        assert!(sync_builtin.java_identity_eq(&local_builtin));
        assert!(local_builtin.builtin_descriptor().unwrap().java_identity_eq(&StandardCharsets::UTF_8));
        assert!(sync_builtin.builtin_descriptor().unwrap().java_identity_eq(&StandardCharsets::UTF_8));
        assert_eq!(local_builtin.charset_class().get_name(), StandardCharsets::UTF_8.java_original_class_name());
        assert!(local_builtin.charset_original_reference_borrow().is::<JavaNioCharsetCharset>());
        assert!(sync_builtin.charset_original_reference().is::<JavaNioCharsetCharset>());
    }

    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__charset_reference_foundation_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        // Exercise the genuinely generated Java getClass call, not only the
        // independent provider trait's metadata forwarding. Names are from the
        // separately captured original-JDK mandatory charset class census.
        for (builtin, expected) in [
            (StandardCharsets::US_ASCII, "sun.nio.cs.US_ASCII"),
            (StandardCharsets::ISO_8859_1, "sun.nio.cs.ISO_8859_1"),
            (StandardCharsets::UTF_8, "sun.nio.cs.UTF_8"),
            (StandardCharsets::UTF_16BE, "sun.nio.cs.UTF_16BE"),
            (StandardCharsets::UTF_16LE, "sun.nio.cs.UTF_16LE"),
            (StandardCharsets::UTF_16, "sun.nio.cs.UTF_16"),
        ] {
            let actual = CharsetReferenceInventory::r#type(&builtin);
            let again = CharsetReferenceInventory::r#type(&builtin);
            assert_eq!(actual.get_name(), expected);
            assert_eq!(builtin.charset_class().get_name(), expected);
            let identity = actual.original_reference_identity().expect("actual builtin Class object");
            assert_eq!(again.original_reference_identity(), Some(identity));
            assert_eq!(builtin.get_class().original_reference_identity(), Some(identity));
        }
        assert!(CharsetReferenceInventory::null_class().checked(), "generated nullable receiver throws a catchable Java NPE");
        assert_eq!(CharsetReferenceInventory::bytes().checked_bytes(), vec![48, 48, 56, 48, 102, 102], "generated direct builtin charset argument");
        send_sync::<JavaSyncCharset>();
        local_lifetime();
        synchronized_lifetime();
        names_and_identity();
    }
}
fn main() { charset_reference_foundation::check(); println!("charset-reference-foundation=0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "charset_reference_runtime_foundation",
        &[new_java2rust::BatchSource::new(
            "CharsetReferenceInventory.java",
            inventory,
        )],
        harness,
    );
    assert_eq!(observed.stdout, "charset-reference-foundation=0\n");
    assert_eq!(observed.stderr, "");
}
