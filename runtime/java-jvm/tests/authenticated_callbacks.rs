use java2rust_jvm::{
    CallbackFrame, CallbackHandler, CallbackPermit, DefinedClass, Error, JavaArgument as A,
    JavaRef, Jvm, Method,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
// This is a fixture-only javap recipe. Production caller permits are derived
// from the compiler-owned classfile parser and expected-definition closure.
struct FixtureGuard {
    files: Vec<(PathBuf, PathBuf, Vec<u8>)>,
}
impl FixtureGuard {
    fn new() -> Self {
        Self { files: Vec::new() }
    }
    fn add(&mut self, path: PathBuf) {
        let canonical = path.canonicalize().expect("guarded fixture/tool path");
        let bytes = std::fs::read(&path).expect("guarded fixture/tool bytes");
        self.files.push((path, canonical, bytes));
    }
    fn unchanged(&self) -> Result<(), String> {
        for (path, canonical, bytes) in &self.files {
            if path
                .canonicalize()
                .map_err(|e| format!("{}: {e}", path.display()))?
                != *canonical
            {
                return Err(format!("guarded path target changed: {}", path.display()));
            }
            let mut file =
                std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut offset = 0;
            let mut chunk = [0u8; 65536];
            loop {
                let count = file
                    .read(&mut chunk)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                if count == 0 {
                    break;
                }
                if bytes.get(offset..offset + count) != Some(&chunk[..count]) {
                    return Err(format!("guarded bytes changed: {}", path.display()));
                }
                offset += count;
            }
            if offset != bytes.len() {
                return Err(format!("guarded length changed: {}", path.display()));
            }
        }
        Ok(())
    }
    fn check(&self) {
        self.unchanged().unwrap_or_else(|error| panic!("{error}"));
    }
}
impl Drop for FixtureGuard {
    fn drop(&mut self) {
        if let Err(error) = self.unchanged() {
            if std::thread::panicking() {
                eprintln!("additional fixture/tool/artifact guard failure: {error}");
                std::process::abort();
            }
            panic!("{error}");
        }
    }
}
fn fixture_command(guard: &FixtureGuard, command: &mut Command) -> Output {
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
    guard.check();
    let output = command
        .output()
        .expect("owned fixture tool child (waited/reaped)");
    guard.check();
    assert!(
        output.status.success(),
        "fixture tool {command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}
fn fixture_classes() -> (FixtureGuard, PathBuf) {
    let jdk = Path::new(env!("JAVA2RUST_JVM_BUILD_JDK"));
    let mut guard = FixtureGuard::new();
    for relative in [
        "bin/java",
        "bin/javac",
        "bin/javap",
        "lib/modules",
        "lib/server/libjvm.so",
        "release",
    ] {
        guard.add(jdk.join(relative));
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/java/authprobe");
    let sources = ["Bridge.java", "Owner.java", "Entry.java"].map(|name| source.join(name));
    for path in &sources {
        guard.add(path.clone());
    }
    let classes = if let Some(path) = std::env::var_os("AUTH_PROBE_CLASSES") {
        PathBuf::from(path)
    } else {
        let root = std::env::temp_dir().join(format!(
            "java2rust-jvm-authenticated-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).expect("fresh private fixture directory");
        let classes = root.join("classes");
        std::fs::create_dir(&classes).unwrap();
        fixture_command(
            &guard,
            Command::new(jdk.join("bin/javac"))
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
                .arg(&classes)
                .args(&sources),
        );
        for name in ["Bridge", "Owner", "Entry", "Entry$1"] {
            guard.add(classes.join(format!("authprobe/{name}.class")));
        }
        let output = fixture_command(
            &guard,
            Command::new(jdk.join("bin/javap"))
                .args(["-J-Xss8m", "-c", "-p", "-s", "-classpath"])
                .arg(&classes)
                .arg("authprobe.Owner"),
        );
        let text = String::from_utf8(output.stdout).expect("javap UTF-8 fixture output");
        let mut method = None;
        let mut descriptor = None;
        let mut sites: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if line.starts_with("  ") && !line.starts_with("   ") && trimmed.ends_with(';') {
                method = if trimmed == "static {};" {
                    Some("<clinit>".to_owned())
                } else if let Some((prefix, _)) = trimmed.split_once('(') {
                    prefix.split_whitespace().last().map(|name| {
                        if name == "authprobe.Owner" {
                            "<init>".into()
                        } else {
                            name.into()
                        }
                    })
                } else {
                    None
                };
                descriptor = None;
            }
            if let Some(value) = trimmed.strip_prefix("descriptor: ") {
                descriptor = Some(value.to_owned());
            }
            if let Some((offset,instruction))=trimmed.split_once(':')
                && instruction.trim_start().starts_with("invokestatic ")
                && instruction.contains("// Method authprobe/Bridge.invoke:(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"){
                let key=(method.clone().expect("callback fixture method"),descriptor.clone().expect("full compiled fixture descriptor"));
                sites.entry(key).or_default().push(offset.parse().expect("actual javap instruction BCI"));
            }
        }
        let mut permit_text = String::new();
        let mut constructors = BTreeSet::new();
        for ((method, descriptor), offsets) in sites {
            let ids: &[i32] = match method.as_str() {
                "<init>" => {
                    constructors.insert(descriptor.clone());
                    &[4, 5, 6]
                }
                "<clinit>" => &[3],
                "hidden" => &[1],
                "instanceHidden" => &[2],
                "outer" => &[9],
                "inner" => &[10],
                "outerFake" => &[11],
                // A deliberate same-owner/wrong-method hostile entry.
                "wrongMethod" => {
                    assert_eq!(offsets.len(), 1);
                    continue;
                }
                _ => panic!("unexpected fixture callback method {method}{descriptor}"),
            };
            assert_eq!(
                ids.len(),
                offsets.len(),
                "actual callback count {method}{descriptor}"
            );
            for (id, bci) in ids.iter().zip(offsets) {
                permit_text.push_str(&format!("{id}\t{method}\t{descriptor}\t{bci}\n"));
            }
        }
        assert_eq!(
            constructors,
            BTreeSet::from(["()V".to_owned(), "(I)V".to_owned()])
        );
        assert_eq!(
            permit_text.lines().count(),
            12,
            "all known fixture sites, both terminal constructors"
        );
        std::fs::write(classes.join("permits.tsv"), permit_text).unwrap();
        classes
    };
    for name in ["Bridge", "Owner", "Entry", "Entry$1"] {
        guard.add(classes.join(format!("authprobe/{name}.class")));
    }
    guard.add(classes.join("permits.tsv"));
    guard.check();
    (guard, classes)
}

fn u(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
fn definitions<'vm>(vm: &'vm Jvm, path: &Path) -> Vec<DefinedClass<'vm>> {
    let loader = vm.new_definition_loader().unwrap();
    ["Bridge", "Owner", "Entry", "Entry$1"]
        .iter()
        .map(|name| {
            vm.define_class(
                &loader,
                &std::fs::read(path.join(format!("authprobe/{name}.class"))).unwrap(),
            )
            .unwrap()
        })
        .collect()
}
fn method<'vm>(
    vm: &'vm Jvm,
    owner: &DefinedClass<'vm>,
    name: &str,
    descriptor: &str,
) -> Method<'vm> {
    vm.declared_method(owner.class(), &u(name), &u(descriptor))
        .unwrap()
}
fn denied(vm: &Jvm, result: java2rust_jvm::Result<'_, java2rust_jvm::JavaValue<'_>>) {
    let Err(Error::Java(error)) = result else {
        panic!("expected actual IllegalAccessError: {result:?}")
    };
    assert_eq!(
        vm.class_name(&vm.class_of(&error).unwrap()).unwrap(),
        u("java.lang.IllegalAccessError")
    );
}
struct Handler<'vm> {
    inner: Method<'vm>,
    bridge: Method<'vm>,
    calls: AtomicUsize,
    rejected_recursive: AtomicUsize,
    wait_hidden: AtomicBool,
    entered: AtomicBool,
    release: AtomicBool,
    completed: AtomicBool,
}
impl CallbackHandler for Handler<'_> {
    fn invoke<'call>(
        &'call self,
        frame: CallbackFrame<'call>,
    ) -> java2rust_jvm::Result<'call, Option<JavaRef<'call>>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if frame.operation == 1 && self.wait_hidden.load(Ordering::SeqCst) {
            self.entered.store(true, Ordering::SeqCst);
            while !self.release.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            self.completed.store(true, Ordering::SeqCst);
        }

        if frame.operation == 9 {
            self.inner.invoke_static(&[])?.into_void()?;
        }
        if frame.operation == 11 {
            let object = frame.vm.load_class(&u("java.lang.Object"), false)?;
            let empty = frame.vm.new_object_array(&object, 0, None)?;
            denied(
                frame.vm,
                self.bridge.invoke_static(&[
                    A::Int(11),
                    A::Reference(None),
                    A::Reference(Some(&empty)),
                ]),
            );
            self.rejected_recursive.fetch_add(1, Ordering::SeqCst);
        }
        Ok(None)
    }
}
fn permits<'vm>(owner: &DefinedClass<'vm>, path: &Path) -> Vec<CallbackPermit<'vm>> {
    std::fs::read_to_string(path.join("permits.tsv"))
        .unwrap()
        .lines()
        .map(|line| {
            let fields = line.split('\t').collect::<Vec<_>>();
            CallbackPermit::new(
                fields[0].parse().unwrap(),
                owner,
                &u(fields[1]),
                &u(fields[2]),
                fields[3].parse().unwrap(),
            )
            .unwrap()
        })
        .collect()
}
#[test]
fn actual_wrapper_callers_are_authenticated_before_any_handler_entry() {
    let (_fixture_guard, path) = fixture_classes();
    let mut vm = Jvm::start("", true).unwrap();
    {
        let defs = definitions(&vm, &path);
        let bridge = &defs[0];
        let owner = &defs[1];
        let entry = &defs[2];
        let permits = permits(owner, &path);
        let handler = Handler {
            inner: method(&vm, owner, "inner", "()V"),
            bridge: method(
                &vm,
                bridge,
                "invoke",
                "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            ),
            calls: AtomicUsize::new(0),
            rejected_recursive: AtomicUsize::new(0),
            wait_hidden: AtomicBool::new(false),
            entered: AtomicBool::new(false),
            release: AtomicBool::new(false),
            completed: AtomicBool::new(false),
        };
        vm.with_authenticated_callbacks(bridge, &permits, &handler, |_| {
            method(&vm, entry, "ordinary", "()V")
                .invoke_static(&[])
                .unwrap()
                .into_void()
                .unwrap();
            assert_eq!(
                handler.calls.load(Ordering::SeqCst),
                9,
                "clinit + hidden + both constructors' field/action sites + instance hidden"
            );
            for name in ["direct", "wrongMethod", "reflection", "handle"] {
                let before = handler.calls.load(Ordering::SeqCst);
                denied(&vm, method(&vm, entry, name, "()V").invoke_static(&[]));
                assert_eq!(handler.calls.load(Ordering::SeqCst), before, "{name}");
            }
            let file = vm
                .new_string(&u(path.join("authprobe/Owner.class").to_str().unwrap()))
                .unwrap();
            let before = handler.calls.load(Ordering::SeqCst);
            denied(
                &vm,
                method(&vm, entry, "otherLoader", "(Ljava/lang/String;)V")
                    .invoke_static(&[A::Reference(Some(&file))]),
            );
            assert_eq!(handler.calls.load(Ordering::SeqCst), before);
            for name in ["worker", "sourceReflection", "reenter"] {
                method(&vm, entry, name, "()V")
                    .invoke_static(&[])
                    .unwrap()
                    .into_void()
                    .unwrap();
            }
            assert_eq!(handler.rejected_recursive.load(Ordering::SeqCst), 1);
            assert_eq!(handler.calls.load(Ordering::SeqCst), 14);
            // StackWalker must reconstruct the same permitted wrapper tuple
            // after HotSpot warms/inlines the tiny Java forwarding methods.
            method(&vm, entry, "hot", "()V")
                .invoke_static(&[])
                .unwrap()
                .into_void()
                .unwrap();
            assert_eq!(handler.calls.load(Ordering::SeqCst), 20014);
        })
        .unwrap();
        assert!(
            vm.with_authenticated_callbacks(bridge, &permits, &handler, |_| ())
                .is_err(),
            "retired actual bridge Class cannot be registered again"
        );
    }
    // Fresh actual definition/loader sessions exercise wrong-ID and wrong-BCI
    // on the correct original private wrapper: neither may reach the handler.
    for wrong_id in [true, false] {
        let defs = definitions(&vm, &path);
        let bridge = &defs[0];
        let owner = &defs[1];
        let entry = &defs[2];
        let mut keys = std::fs::read_to_string(path.join("permits.tsv"))
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for key in &mut keys {
            let mut f = key.split('\t').map(str::to_owned).collect::<Vec<_>>();
            if f[0] == "1" {
                if wrong_id {
                    f[0] = "99".into();
                } else {
                    f[3] = (f[3].parse::<i32>().unwrap() + 1).to_string();
                }
                *key = f.join("\t");
            }
        }
        let permits = keys
            .iter()
            .map(|line| {
                let f = line.split('\t').collect::<Vec<_>>();
                CallbackPermit::new(
                    f[0].parse().unwrap(),
                    owner,
                    &u(f[1]),
                    &u(f[2]),
                    f[3].parse().unwrap(),
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let handler = Handler {
            inner: method(&vm, owner, "inner", "()V"),
            bridge: method(
                &vm,
                bridge,
                "invoke",
                "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            ),
            calls: AtomicUsize::new(0),
            rejected_recursive: AtomicUsize::new(0),
            wait_hidden: AtomicBool::new(false),
            entered: AtomicBool::new(false),
            release: AtomicBool::new(false),
            completed: AtomicBool::new(false),
        };
        vm.with_authenticated_callbacks(bridge, &permits, &handler, |_| {
            denied(
                &vm,
                method(&vm, entry, "onlyHidden", "()V").invoke_static(&[]),
            );
            assert_eq!(
                handler.calls.load(Ordering::SeqCst),
                1,
                "only legitimate class initialization may run"
            );
        })
        .unwrap();
    }
    // Auth metadata must share the existing in-flight handler lease: cleanup
    // cannot free its globals/context while a permitted Java worker is inside.
    {
        let defs = definitions(&vm, &path);
        let bridge = &defs[0];
        let owner = &defs[1];
        let entry = &defs[2];
        let keys = permits(owner, &path);
        let handler = Handler {
            inner: method(&vm, owner, "inner", "()V"),
            bridge: method(
                &vm,
                bridge,
                "invoke",
                "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            ),
            calls: AtomicUsize::new(0),
            rejected_recursive: AtomicUsize::new(0),
            wait_hidden: AtomicBool::new(true),
            entered: AtomicBool::new(false),
            release: AtomicBool::new(false),
            completed: AtomicBool::new(false),
        };
        let leaving = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let start = std::time::Instant::now();
                while !leaving.load(Ordering::SeqCst)
                    && start.elapsed() < std::time::Duration::from_secs(5)
                {
                    std::thread::yield_now();
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                handler.release.store(true, Ordering::SeqCst);
            });
            vm.with_authenticated_callbacks(bridge, &keys, &handler, |_| {
                method(&vm, entry, "startWorker", "()V")
                    .invoke_static(&[])
                    .unwrap()
                    .into_void()
                    .unwrap();
                let start = std::time::Instant::now();
                while !handler.entered.load(Ordering::SeqCst) {
                    assert!(
                        start.elapsed() < std::time::Duration::from_secs(4),
                        "Java worker did not enter permitted handler"
                    );
                    std::thread::yield_now();
                }
                leaving.store(true, Ordering::SeqCst);
            })
            .unwrap();
            assert!(
                handler.completed.load(Ordering::SeqCst),
                "authenticated cleanup returned before handler drain"
            );
        });
        method(&vm, entry, "joinWorker", "()V")
            .invoke_static(&[])
            .unwrap()
            .into_void()
            .unwrap();
    }
    vm.close().unwrap();
}
