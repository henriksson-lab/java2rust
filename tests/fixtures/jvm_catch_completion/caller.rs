include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>, name: &str) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get(name)
            .expect("owned Source definition")
            .class()
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        descriptor: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm
            .declared_method(
                class(ctx, "catchprobe.CatchProbe"),
                &u(name),
                &u(descriptor),
            )?
            .invoke_virtual(Some(object), args)
    }
    fn number<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        object: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(name), &u("I"))?
            .get_int(Some(object))
    }
    fn marks<'vm>(ctx: &JvmContext<'vm>, object: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        number(ctx, "catchprobe.CatchProbe", object, "marks")
    }
    fn set_failure<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        failure: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(
                class(ctx, "catchprobe.CatchProbe"),
                &u(name),
                &u("Ljava/lang/RuntimeException;"),
            )?
            .set_reference(Some(object), failure)
    }
    fn thrown<'vm>(result: java2rust_jvm::Result<'vm, JavaValue<'vm>>) -> JavaRef<'vm> {
        match result {
            Err(Error::Java(error)) => error,
            other => panic!("expected Java Throwable: {other:?}"),
        }
    }
    fn name<'vm>(vm: &'vm Jvm, value: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, String> {
        Ok(String::from_utf16(&vm.class_name(&vm.class_of(value)?)?).unwrap())
    }
    fn cause<'vm>(
        vm: &'vm Jvm,
        error: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        let throwable = vm.load_class(&u("java.lang.Throwable"), false)?;
        vm.declared_method(&throwable, &u("getCause"), &u("()Ljava/lang/Throwable;"))?
            .invoke_virtual(Some(error), &[])?
            .into_reference()
    }
    fn empty<'vm>(vm: &'vm Jvm, binary: &str) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let class = vm.load_class(&u(binary), false)?;
        vm.declared_constructor(&class, &u("()V"))?
            .begin_birth()?
            .finish(&[])
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for binary in [
            "catchprobe.CatchProbe",
            "catchprobe.CloneBase",
            "catchprobe.CloneChild",
            "catchprobe.NonCloneableProbe",
            "catchprobe.CatchCompletionOracle",
        ] {
            assert!(
                matches!(vm.load_class(&u(binary), false), Err(Error::Java(_))),
                "no original Source algorithms on runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let probe = vm
                .declared_constructor(class(ctx, "catchprobe.CatchProbe"), &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let argument = empty(&vm, "java.lang.IllegalArgumentException")?;
            let state = empty(&vm, "java.lang.IllegalStateException")?;
            let runtime = empty(&vm, "java.lang.RuntimeException")?;
            set_failure(ctx, &probe, "failure", Some(&argument))?;
            for (tag, mode) in [("normal", 0), ("return", 1), ("subtype", 2)] {
                println!(
                    "flow-{tag}={}:{}",
                    call(ctx, &probe, "flow", "(I)I", &[A::Int(mode)])?.into_int()?,
                    marks(ctx, &probe)?
                );
            }
            set_failure(ctx, &probe, "failure", Some(&runtime))?;
            println!(
                "flow-runtime={}:{}",
                call(ctx, &probe, "flow", "(I)I", &[A::Int(2)])?.into_int()?,
                marks(ctx, &probe)?
            );
            for (tag, failure) in [
                ("argument", &argument),
                ("state", &state),
                ("runtime", &runtime),
            ] {
                set_failure(ctx, &probe, "failure", Some(failure))?;
                println!(
                    "multi-{tag}={}",
                    call(ctx, &probe, "multi", "()I", &[])?.into_int()?
                );
            }
            println!(
                "nested-normal={}",
                call(ctx, &probe, "nested", "(I)I", &[A::Int(0)])?.into_int()?
            );
            for (tag, failure) in [("inner", &argument), ("outer", &runtime)] {
                set_failure(ctx, &probe, "failure", Some(failure))?;
                println!(
                    "nested-{tag}={}",
                    call(ctx, &probe, "nested", "(I)I", &[A::Int(1)])?.into_int()?
                );
            }
            let rethrow = thrown(call(ctx, &probe, "rethrow", "()V", &[]));
            println!("rethrow={}", vm.same(Some(&rethrow), Some(&runtime))?);
            let wrapped = thrown(call(ctx, &probe, "wrap", "()V", &[]));
            assert_eq!(
                name(&vm, &wrapped)?,
                "java.lang.UnsupportedOperationException"
            );
            println!(
                "wrap={}",
                vm.same(cause(&vm, &wrapped)?.as_ref(), Some(&runtime))?
            );
            set_failure(ctx, &probe, "failure", Some(&argument))?;
            set_failure(ctx, &probe, "secondary", Some(&state))?;
            let caught = thrown(call(ctx, &probe, "catchThrows", "()V", &[]));
            println!(
                "catch-throws={}:{}",
                vm.same(Some(&caught), Some(&state))?,
                marks(ctx, &probe)?
            );
            println!(
                "exception={}",
                call(
                    ctx,
                    &probe,
                    "classify",
                    "(Ljava/lang/Throwable;)I",
                    &[A::Reference(Some(&runtime))]
                )?
                .into_int()?
            );
            let error = empty(&vm, "java.lang.AssertionError")?;
            let caught = thrown(call(
                ctx,
                &probe,
                "classify",
                "(Ljava/lang/Throwable;)I",
                &[A::Reference(Some(&error))],
            ));
            println!("error={}", vm.same(Some(&caught), Some(&error))?);
            set_failure(ctx, &probe, "failure", None)?;
            println!(
                "throw-null={}",
                call(ctx, &probe, "nullCase", "()I", &[])?.into_int()?
            );
            let shared = empty(&vm, "java.lang.Object")?;
            let values = empty(&vm, "java.util.ArrayList")?;
            let array_list = vm.load_class(&u("java.util.ArrayList"), false)?;
            let add = vm.declared_method(&array_list, &u("add"), &u("(Ljava/lang/Object;)Z"))?;
            add.invoke_virtual(Some(&values), &[A::Reference(Some(&shared))])?
                .into_boolean()?;
            let child = class(ctx, "catchprobe.CloneChild");
            let source = vm
                .declared_constructor(child, &u("(Ljava/lang/Object;Ljava/util/List;II)V"))?
                .begin_birth()?
                .finish(&[
                    A::Reference(Some(&shared)),
                    A::Reference(Some(&values)),
                    A::Int(7),
                    A::Int(77),
                ])?;
            let base = class(ctx, "catchprobe.CloneBase");
            let copy = vm
                .declared_method(base, &u("copy"), &u("()Lcatchprobe/CloneBase;"))?
                .invoke_virtual(Some(&source), &[])?
                .into_reference()?
                .unwrap();
            let copied_shared = vm
                .declared_field(base, &u("shared"), &u("Ljava/lang/Object;"))?
                .get_reference(Some(&copy))?;
            let copied_values = vm
                .declared_field(base, &u("values"), &u("Ljava/util/List;"))?
                .get_reference(Some(&copy))?
                .unwrap();
            let source_class = vm.class_of(&source)?;
            let copy_class = vm.class_of(&copy)?;
            let births = vm
                .declared_field(base, &u("births"), &u("I"))?
                .get_static()?
                .into_int()?;
            println!(
                "clone={}:{}:{}:{}:{}:{}:{}",
                !vm.same(Some(&source), Some(&copy))?,
                vm.same(
                    Some(source_class.as_reference()),
                    Some(copy_class.as_reference())
                )?,
                births,
                vm.same(copied_shared.as_ref(), Some(&shared))?,
                vm.same(Some(&copied_values), Some(&values))?,
                number(ctx, "catchprobe.CloneBase", &copy, "number")?,
                number(ctx, "catchprobe.CloneChild", &copy, "child")?
            );
            vm.declared_field(base, &u("number"), &u("I"))?
                .set_int(Some(&copy), 9)?;
            add.invoke_virtual(Some(&copied_values), &[A::Reference(None)])?
                .into_boolean()?;
            let size = vm.declared_method(&array_list, &u("size"), &u("()I"))?;
            println!(
                "clone-mutation={}:{}:{}:{}",
                number(ctx, "catchprobe.CloneBase", &source, "number")?,
                number(ctx, "catchprobe.CloneBase", &copy, "number")?,
                size.invoke_virtual(Some(&values), &[])?.into_int()?,
                size.invoke_virtual(Some(&copied_values), &[])?.into_int()?
            );
            let nonclass = class(ctx, "catchprobe.NonCloneableProbe");
            let noncloneable = vm
                .declared_constructor(nonclass, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let error = thrown(
                vm.declared_method(nonclass, &u("copy"), &u("()Ljava/lang/Object;"))?
                    .invoke_virtual(Some(&noncloneable), &[]),
            );
            assert_eq!(
                name(&vm, &error)?,
                "java.lang.UnsupportedOperationException"
            );
            let original = vm
                .declared_field(nonclass, &u("caught"), &u("Ljava/lang/Throwable;"))?
                .get_reference(Some(&noncloneable))?;
            let underlying = cause(&vm, &error)?.unwrap();
            println!(
                "noncloneable={}:{}",
                name(&vm, &underlying)?,
                vm.same(Some(&underlying), original.as_ref())?
            );
            vm.declared_field(class(ctx, "catchprobe.CatchProbe"), &u("marks"), &u("I"))?
                .set_int(Some(&probe), 0)?;
            for (index, sample) in [
                Some("1.25"),
                Some("NaN"),
                Some("Infinity"),
                Some("0x1.8p1"),
                Some(" 2.0 "),
                Some("bad"),
                None,
            ]
            .into_iter()
            .enumerate()
            {
                let text = sample.map(|text| vm.new_string(&u(text))).transpose()?;
                let outcome = match call(
                    ctx,
                    &probe,
                    "discardDouble",
                    "(Ljava/lang/String;)V",
                    &[A::Reference(text.as_ref())],
                ) {
                    Ok(value) => {
                        value.into_void()?;
                        "ok".into()
                    }
                    Err(Error::Java(error)) => name(&vm, &error)?,
                    Err(error) => return Err(error),
                };
                println!("double-{index}={outcome}:{}", marks(ctx, &probe)?);
            }
            set_failure(ctx, &probe, "failure", Some(&runtime))?;
            println!(
                "slot-collision={}",
                call(ctx, &probe, "slotCollision", "()I", &[])?.into_int()?
            );
            println!(
                "uninitialized-catch={}",
                call(ctx, &probe, "uninitialized", "(I)I", &[A::Int(0)])?.into_int()?
            );
            println!(
                "uninitialized-normal={}",
                call(ctx, &probe, "uninitialized", "(I)I", &[A::Int(1)])?.into_int()?
            );
            let copied = vm
                .declared_method(base, &u("copyValues"), &u("()Lcatchprobe/CloneBase;"))?
                .invoke_virtual(Some(&source), &[])?
                .into_reference()?
                .unwrap();
            let copied_class = vm.class_of(&copied)?;
            let copied_shared = vm
                .declared_field(base, &u("shared"), &u("Ljava/lang/Object;"))?
                .get_reference(Some(&copied))?;
            let copied_list = vm
                .declared_field(base, &u("values"), &u("Ljava/util/List;"))?
                .get_reference(Some(&copied))?
                .unwrap();
            let element = vm
                .declared_method(&array_list, &u("get"), &u("(I)Ljava/lang/Object;"))?
                .invoke_virtual(Some(&copied_list), &[A::Int(0)])?
                .into_reference()?;
            let births = vm
                .declared_field(base, &u("births"), &u("I"))?
                .get_static()?
                .into_int()?;
            println!(
                "copy-values={}:{}:{}:{}:{}:{}",
                !vm.same(Some(&source), Some(&copied))?,
                vm.same(
                    Some(source_class.as_reference()),
                    Some(copied_class.as_reference())
                )?,
                births,
                vm.same(copied_shared.as_ref(), Some(&shared))?,
                !vm.same(Some(&copied_list), Some(&values))?,
                vm.same(element.as_ref(), Some(&shared))?
            );
            add.invoke_virtual(Some(&copied_list), &[A::Reference(Some(&shared))])?
                .into_boolean()?;
            println!(
                "copy-values-mutation={}:{}",
                size.invoke_virtual(Some(&values), &[])?.into_int()?,
                size.invoke_virtual(Some(&copied_list), &[])?.into_int()?
            );
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run();
}
