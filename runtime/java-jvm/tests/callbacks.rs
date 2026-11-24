use java2rust_jvm::{CallbackFrame, CallbackHandler, Error, Field, JavaRef, Jvm};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn units(value: &str) -> Vec<u16> {
    value.encode_utf16().collect()
}
fn throw_class(vm: &Jvm, error: Error<'_>, expected: &str) {
    let Error::Java(throwable) = error else {
        panic!("expected actual Java Throwable: {error:?}")
    };
    assert_eq!(
        vm.class_name(&vm.class_of(&throwable).unwrap()).unwrap(),
        units(expected)
    );
}
fn compile_fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "java2rust-jvm-callbacks-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let classes = root.join("classes");
    std::fs::create_dir(&classes).unwrap();
    let mut command = Command::new(Path::new(env!("JAVA2RUST_JVM_BUILD_JDK")).join("bin/javac"));
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
    command
        .args([
            "-J-Xss8m",
            "-g",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
            "",
            "-sourcepath",
            "",
            "-d",
        ])
        .arg(&classes);
    for source in [
        "CallbackProbe.java",
        "CallbackConstructed.java",
        "BadCallbackProbe.java",
    ] {
        command.arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/java")
                .join(source),
        );
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    classes
}
fn none<'a>(_: CallbackFrame<'a>) -> java2rust_jvm::Result<'a, Option<JavaRef<'a>>> {
    Ok(None)
}

// One JVM attempt per process; panic policy is checked in a separate subprocess.
#[test]
fn scoped_callbacks_preserve_reentry_throwables_and_borrowed_context() {
    let classes = std::env::var_os("JAVA2RUST_CALLBACK_PANIC_CLASSES")
        .map(PathBuf::from)
        .unwrap_or_else(compile_fixture);
    let mut vm = Jvm::start("", true).unwrap();
    {
        let loader = vm.new_definition_loader().unwrap();
        let bridge = vm
            .define_class(
                &loader,
                &std::fs::read(classes.join("CallbackProbe.class")).unwrap(),
            )
            .unwrap();
        let constructed = vm
            .define_class(
                &loader,
                &std::fs::read(classes.join("CallbackConstructed.class")).unwrap(),
            )
            .unwrap();
        let receiver = vm.new_public_zero(bridge.class()).unwrap();
        if std::env::var_os("JAVA2RUST_CALLBACK_PANIC_CLASSES").is_some() {
            fn panic_handler<'a>(
                frame: CallbackFrame<'a>,
            ) -> java2rust_jvm::Result<'a, Option<JavaRef<'a>>> {
                if std::env::var("JAVA2RUST_CALLBACK_ERROR_KIND").as_deref() == Ok("wrong-object") {
                    // Safe public construction: C must refuse BEFORE JNI Throw.
                    return Err(Error::Java(frame.vm.new_string(&[65])?));
                }
                panic!("intentional Rust callback panic")
            }
            vm.with_callbacks(&bridge, &panic_handler, |_| {
                vm.call_public_void_zero(&receiver, &units("panicEntry"))
                    .unwrap()
            })
            .unwrap();
            panic!("host panic incorrectly returned normally");
        }
        let bad = vm
            .define_class(
                &loader,
                &std::fs::read(classes.join("BadCallbackProbe.class")).unwrap(),
            )
            .unwrap();
        assert!(
            matches!(vm.with_callbacks(&bad, &none, |_| ()),Err(Error::Host(error))if error.code==-104)
        );
        let count = vm
            .declared_field(bridge.class(), &units("count"), &units("I"))
            .unwrap();
        let ctor_count = vm
            .declared_field(constructed.class(), &units("count"), &units("I"))
            .unwrap();
        let ctor_name = vm
            .declared_field(
                constructed.class(),
                &units("name"),
                &units("Ljava/lang/String;"),
            )
            .unwrap();
        let borrowed = String::from("borrowed handler stack context");
        let calls = AtomicUsize::new(0);
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Mutex::new(release_rx);
        struct Handler<'a, 'vm> {
            borrowed: &'a str,
            calls: &'a AtomicUsize,
            count: &'a Field<'vm>,
            ctor_count: &'a Field<'vm>,
            ctor_name: &'a Field<'vm>,
            entered_tx: &'a mpsc::Sender<()>,
            release_rx: &'a Mutex<mpsc::Receiver<()>>,
        }
        impl CallbackHandler for Handler<'_, '_> {
            fn invoke<'call>(
                &'call self,
                frame: CallbackFrame<'call>,
            ) -> java2rust_jvm::Result<'call, Option<JavaRef<'call>>> {
                assert_eq!(self.borrowed, "borrowed handler stack context");
                self.calls.fetch_add(1, Ordering::SeqCst);
                match frame.operation {
                    1 => {
                        assert_eq!(frame.slots.as_ref().unwrap().len(), 4);
                        frame.vm.call_public_void_zero(
                            frame.receiver.as_ref().unwrap(),
                            &units("assertCallbackThread"),
                        )?;
                        Ok(frame.slots.as_ref().unwrap()[1].clone())
                    }
                    2 => Err(Error::Java(
                        frame.slots.as_ref().unwrap()[0].clone().unwrap(),
                    )),
                    3 => {
                        frame.vm.call_public_void_zero(
                            frame.receiver.as_ref().unwrap(),
                            &units("reenter"),
                        )?;
                        Ok(None)
                    }
                    4 => Ok(frame.slots.as_ref().unwrap()[0].clone()),
                    5 => {
                        assert!(frame.slots.is_none());
                        Ok(None)
                    }
                    6 => {
                        assert!(frame.receiver.is_none());
                        assert!(frame.slots.as_ref().unwrap()[0].is_none());
                        Ok(None)
                    }
                    7 => {
                        self.count.set_int(frame.receiver.as_ref(), 17)?;
                        Ok(None)
                    }
                    8 => {
                        self.entered_tx.send(()).unwrap();
                        self.release_rx.lock().unwrap().recv().unwrap();
                        Ok(None)
                    }
                    10 => {
                        self.ctor_count.set_int(frame.receiver.as_ref(), -1)?;
                        Ok(None)
                    }
                    11 => {
                        assert_eq!(self.ctor_count.get_int(frame.receiver.as_ref())?, -1);
                        Ok(frame.slots.as_ref().unwrap()[0].clone())
                    }
                    12 => {
                        let actual = self
                            .ctor_name
                            .get_reference(frame.receiver.as_ref())?
                            .unwrap();
                        assert!(
                            frame
                                .vm
                                .same(Some(&actual), frame.slots.as_ref().unwrap()[0].as_ref())?
                        );
                        self.ctor_count.set_int(frame.receiver.as_ref(), 7)?;
                        Ok(None)
                    }
                    operation => panic!("unexpected callback operation {operation}"),
                }
            }
        }
        let handler = Handler {
            borrowed: &borrowed,
            calls: &calls,
            count: &count,
            ctor_count: &ctor_count,
            ctor_name: &ctor_name,
            entered_tx: &entered_tx,
            release_rx: &release_rx,
        };
        vm.with_callbacks(&bridge,&handler,|token| {
            std::mem::forget(token);
            vm.call_public_void_zero(&receiver,&units("drive")).unwrap();
            vm.call_public_void_zero(&receiver,&units("driveThread")).unwrap();
            let object = vm.new_public_zero(constructed.class()).unwrap();
            assert_eq!(ctor_count.get_int(Some(&object)).unwrap(),7);
            let name = ctor_name.get_reference(Some(&object)).unwrap().unwrap();
            assert_eq!(vm.string_units(&name).unwrap(),[65,0xd800,66]);
            assert!(ctor_name.is_final());
            assert!(matches!(ctor_name.set_reference(Some(&object),Some(&name)),Err(Error::Host(error))if error.code==-7));
            assert!(matches!(vm.with_callbacks(&bridge,&none, |_| ()),Err(Error::Host(error))if error.code==-103));
        }).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 17);
        vm.call_public_void_zero(&receiver, &units("afterClose"))
            .unwrap();
        assert!(
            matches!(vm.with_callbacks(&bridge,&none, |_| ()),Err(Error::Host(error))if error.code==-106)
        );
        let panic_bridge = vm
            .define_class(
                &vm.new_definition_loader().unwrap(),
                &std::fs::read(classes.join("CallbackProbe.class")).unwrap(),
            )
            .unwrap();
        // An outer Rust panic still drains/unregisters before resuming its exact payload.
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            vm.with_callbacks(&panic_bridge, &handler, |_| {
                std::panic::panic_any(12345_u64)
            })
        }));
        assert_eq!(*panic.unwrap_err().downcast::<u64>().unwrap(), 12345);
        vm.call_public_void_zero(&receiver, &units("afterClose"))
            .unwrap();
        // Fresh actual Class identity is required for every new session.
        let daemon_bridge = vm
            .define_class(
                &vm.new_definition_loader().unwrap(),
                &std::fs::read(classes.join("CallbackProbe.class")).unwrap(),
            )
            .unwrap();
        let daemon_receiver = vm.new_public_zero(daemon_bridge.class()).unwrap();
        // Cleanup waits for an admitted foreign daemon callback while captures live.
        std::thread::scope(|scope| {
            scope.spawn(move || {
                entered_rx.recv().unwrap();
                std::thread::sleep(Duration::from_millis(50));
                release_tx.send(()).unwrap();
            });
            let start = Instant::now();
            vm.with_callbacks(&daemon_bridge, &handler, |token| {
                std::mem::forget(token);
                // An older actual Class cannot dispatch this new handler.
                vm.call_public_void_zero(&receiver, &units("afterClose"))
                    .unwrap();
                assert_eq!(calls.load(Ordering::SeqCst), 17);
                vm.call_public_void_zero(&daemon_receiver, &units("startBlockedDaemon"))
                    .unwrap();
                // Wait until the native handler is definitely admitted before returning.
                while calls.load(Ordering::SeqCst) < 18 {
                    std::thread::yield_now();
                }
            })
            .unwrap();
            assert!(start.elapsed() >= Duration::from_millis(40));
        });
        vm.call_public_void_zero(&daemon_receiver, &units("joinDaemon"))
            .unwrap();
        vm.call_public_void_zero(&receiver, &units("afterClose"))
            .unwrap();
        throw_class(
            &vm,
            vm.load_class(&units("not.present.CallbackAbsent"), false)
                .unwrap_err(),
            "java.lang.ClassNotFoundException",
        );
        // Both a host panic and safe API's incorrectly typed Error::Java
        // must fail-stop without an invalid JNI Throw or fabricated Throwable.
        for (kind, expected) in [
            ("panic", "Rust panic"),
            ("wrong-object", "non-Throwable Java error object"),
        ] {
            let exe = std::env::current_exe().unwrap();
            let stdout = classes
                .parent()
                .unwrap()
                .join(format!("{kind}-child.stdout"));
            let stderr = classes
                .parent()
                .unwrap()
                .join(format!("{kind}-child.stderr"));
            let mut child = Command::new(exe)
                .args([
                    "--exact",
                    "scoped_callbacks_preserve_reentry_throwables_and_borrowed_context",
                    "--nocapture",
                ])
                .env("JAVA2RUST_CALLBACK_PANIC_CLASSES", &classes)
                .env("JAVA2RUST_CALLBACK_ERROR_KIND", kind)
                .env("RUST_MIN_STACK", "8388608")
                .stdout(Stdio::from(std::fs::File::create(&stdout).unwrap()))
                .stderr(Stdio::from(std::fs::File::create(&stderr).unwrap()))
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            let status = loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status;
                }
                if Instant::now() > deadline {
                    child.kill().unwrap();
                    child.wait().unwrap();
                    panic!("{kind} child timeout; reaped");
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            assert!(!status.success());
            let error = std::fs::read_to_string(stderr).unwrap();
            assert!(
                error.contains(&format!("host callback failure: {expected}")),
                "{error}"
            );
            for invalid in [
                "WARNING in native method",
                "FATAL ERROR",
                "JNI DETECTED ERROR",
            ] {
                assert!(!error.contains(invalid), "{error}");
            }
        }
        println!(
            "JNI_CALLBACK_EVIDENCE borrowed=true forgotten_token=true exact_throwable=true reentry=true java_thread=true null_transport=true final_string_putfield=true daemon_drain=true one_shot_class=true retired_class_ule=true outer_panic_cleanup=true late_ule=true host_panic_abort=true wrong_throwable_refused=true"
        );
    }
    vm.close().unwrap();
}
