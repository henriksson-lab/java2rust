include!("component.rs");
mod probe_local {
    use super::{JvmContext, with_selected_jvm_callbacks};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, Jvm};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>, name: &str) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get(name)
            .expect("bundle-owned definition")
            .class()
    }
    fn state<'vm>(ctx: &JvmContext<'vm>, name: &str) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, "DeliveryState"), &u(name), &u("I"))?
            .get_static()?
            .into_int()
    }
    fn value<'vm>(ctx: &JvmContext<'vm>, p: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, "DeliveryProbe"), &u("value"), &u("I"))?
            .get_int(Some(p))
    }
    fn field<'vm>(
        ctx: &JvmContext<'vm>,
        p: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        ctx.vm
            .declared_field(
                class(ctx, "DeliveryProbe"),
                &u(name),
                &u("Ljava/lang/Object;"),
            )?
            .get_reference(Some(p))
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in ["DeliveryState", "DeliveryProbe", "DeliveryOracle"] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original algorithms absent from JVM classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let object = vm.load_class(&u("java.lang.Object"), false)?;
            let object_ctor = vm.declared_constructor(&object, &u("()V"))?;
            let input = object_ctor.begin_birth()?.finish(&[])?;
            let other = object_ctor.begin_birth()?.finish(&[])?;
            println!("before={}", state(ctx, "boots")?);
            let c = class(ctx, "DeliveryProbe");
            let ctor = vm.declared_constructor(c, &u("(Ljava/lang/Object;)V"))?;
            let first = ctor.begin_birth()?.finish(&[A::Reference(Some(&input))])?;
            println!(
                "first={}:{}:{}:{}:{}",
                state(ctx, "boots")?,
                state(ctx, "marks")?,
                value(ctx, &first)?,
                vm.same(field(ctx, &first, "ref")?.as_ref(), Some(&input))?,
                vm.same(field(ctx, &first, "kept")?.as_ref(), Some(&input))?
            );
            let token_method = vm.declared_method(c, &u("token"), &u("()Ljava/lang/String;"))?;
            let token = token_method
                .invoke_virtual(Some(&first), &[])?
                .into_reference()?
                .unwrap();
            let second_token = token_method
                .invoke_virtual(Some(&first), &[])?
                .into_reference()?
                .unwrap();
            let static_token = vm
                .declared_field(c, &u("TOKEN"), &u("Ljava/lang/String;"))?
                .get_static()?
                .into_reference()?
                .unwrap();
            println!(
                "token={}:{}",
                String::from_utf16(&vm.string_units(&token)?).unwrap(),
                vm.same(Some(&second_token), Some(&static_token))?
            );
            let alias =
                vm.declared_method(c, &u("alias"), &u("(Ljava/lang/Object;)Ljava/lang/Object;"))?;
            let previous = alias
                .invoke_virtual(Some(&first), &[A::Reference(Some(&other))])?
                .into_reference()?;
            println!(
                "alias={}:{}:{}",
                vm.same(previous.as_ref(), Some(&input))?,
                vm.same(field(ctx, &first, "ref")?.as_ref(), Some(&other))?,
                vm.same(field(ctx, &first, "kept")?.as_ref(), Some(&input))?
            );
            println!(
                "change={}",
                vm.declared_method(c, &u("change"), &u("(I)I"))?
                    .invoke_virtual(Some(&first), &[A::Int(5)])?
                    .into_int()?
            );
            let ex = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&ex, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            let fail = vm.declared_method(c, &u("fail"), &u("(Ljava/lang/RuntimeException;)V"))?;
            let caught = match fail.invoke_virtual(Some(&first), &[A::Reference(Some(&failure))]) {
                Err(Error::Java(error)) => error,
                other => panic!("expected actual retained Throwable: {other:?}"),
            };
            println!(
                "throw={}:{}:{}",
                vm.same(Some(&caught), Some(&failure))?,
                vm.same(field(ctx, &first, "ref")?.as_ref(), Some(&input))?,
                value(ctx, &first)?
            );
            let previous = alias
                .invoke_virtual(Some(&first), &[A::Reference(None)])?
                .into_reference()?;
            println!(
                "null-alias={}:{}",
                vm.same(previous.as_ref(), Some(&input))?,
                field(ctx, &first, "ref")?.is_none()
            );
            let second = ctor.begin_birth()?.finish(&[A::Reference(None)])?;
            println!(
                "second={}:{}:{}:{}:{}:{}",
                state(ctx, "boots")?,
                state(ctx, "marks")?,
                value(ctx, &second)?,
                field(ctx, &second, "ref")?.is_none(),
                field(ctx, &second, "kept")?.is_none(),
                !vm.same(Some(&first), Some(&second))?
            );
            let error = match fail.invoke_virtual(Some(&first), &[A::Reference(None)]) {
                Err(Error::Java(error)) => error,
                other => panic!("expected actual throw-nullNPE: {other:?}"),
            };
            let name = vm.class_name(&vm.class_of(&error)?)?;
            assert_eq!(name, u("java.lang.NullPointerException"));
            println!(
                "throw-null={}:{}",
                String::from_utf16(&name).unwrap(),
                vm.same(field(ctx, &first, "ref")?.as_ref(), Some(&input))?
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
