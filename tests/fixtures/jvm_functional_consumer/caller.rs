include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, Jvm};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>, name: &str) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get(name)
            .expect("bundle-owned Source class")
            .class()
    }
    fn number<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, "functionalprobe.SourceState"), &u(name), &u("I"))?
            .get_int(Some(object))
    }
    fn factories<'vm>(ctx: &JvmContext<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(
                class(ctx, "functionalprobe.SourceState"),
                &u("factories"),
                &u("I"),
            )?
            .get_static()?
            .into_int()
    }
    fn exception_name<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, java2rust_jvm::JavaValue<'vm>>,
    ) -> java2rust_jvm::Result<'vm, String> {
        let error = match result {
            Err(Error::Java(error)) => error,
            other => panic!("expected Java exception: {other:?}"),
        };
        Ok(String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap())
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "functionalprobe.SourceState",
            "functionalprobe.SourceConsumerFactory",
            "functionalprobe.FunctionalConsumerOracle",
        ] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original Source algorithms absent from runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            println!("before={}", factories(ctx)?);
            let get = vm.declared_method(
                class(ctx, "functionalprobe.SourceConsumerFactory"),
                &u("get"),
                &u("()Ljava/util/function/Consumer;"),
            )?;
            let consumer = get.invoke_static(&[])?.into_reference()?.unwrap();
            let same = get.invoke_static(&[])?.into_reference()?.unwrap();
            println!(
                "factory={}:{}",
                factories(ctx)?,
                vm.same(Some(&consumer), Some(&same))?
            );
            let iface = vm.load_class(&u("java.util.function.Consumer"), false)?;
            let accept = vm
                .declared_method(&iface, &u("accept"), &u("(Ljava/lang/Object;)V"))?
                .prepare_public_interface()?;
            let ctor =
                vm.declared_constructor(class(ctx, "functionalprobe.SourceState"), &u("(I)V"))?;
            let first = ctor.begin_birth()?.finish(&[A::Int(10)])?;
            let second = ctor.begin_birth()?.finish(&[A::Int(100)])?;
            accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&first))])?;
            println!(
                "first={}:{}",
                number(ctx, &first, "calls")?,
                number(ctx, &first, "value")?
            );
            vm.declared_field(
                class(ctx, "functionalprobe.SourceState"),
                &u("value"),
                &u("I"),
            )?
            .set_int(Some(&first), 30)?;
            accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&first))])?;
            println!(
                "mutated={}:{}",
                number(ctx, &first, "calls")?,
                number(ctx, &first, "value")?
            );
            accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&second))])?;
            println!(
                "second={}:{}:{}",
                number(ctx, &second, "calls")?,
                number(ctx, &second, "value")?,
                !vm.same(Some(&first), Some(&second))?
            );
            println!(
                "null={}:{}",
                exception_name(
                    &vm,
                    accept.invoke_interface(Some(&consumer), &[A::Reference(None)])
                )?,
                number(ctx, &first, "calls")?
            );
            let object = vm.load_class(&u("java.lang.Object"), false)?;
            let wrong = vm
                .declared_constructor(&object, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            println!(
                "wrong={}:{}:{}",
                exception_name(
                    &vm,
                    accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&wrong))])
                )?,
                number(ctx, &first, "calls")?,
                number(ctx, &second, "calls")?
            );
            let error_class = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&error_class, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            let field = vm.declared_field(
                class(ctx, "functionalprobe.SourceState"),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?;
            field.set_reference(Some(&first), Some(&failure))?;
            let caught =
                match accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&first))]) {
                    Err(Error::Java(error)) => error,
                    other => panic!("expected retained Throwable: {other:?}"),
                };
            println!(
                "throw={}:{}:{}",
                vm.same(Some(&caught), Some(&failure))?,
                number(ctx, &first, "calls")?,
                number(ctx, &first, "value")?
            );
            field.set_reference(Some(&first), None)?;
            accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&first))])?;
            println!(
                "recovered={}:{}",
                number(ctx, &first, "calls")?,
                number(ctx, &first, "value")?
            );
            accept.invoke_interface(Some(&consumer), &[A::Reference(Some(&second))])?;
            println!(
                "independent={}:{}:{}:{}:{}",
                number(ctx, &second, "calls")?,
                number(ctx, &second, "value")?,
                number(ctx, &first, "calls")?,
                number(ctx, &first, "value")?,
                factories(ctx)?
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
