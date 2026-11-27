include!("component.rs");
mod probe_local {
    use super::{JvmContext, with_selected_jvm_callbacks};
    use java2rust_jvm::{Error, JavaArgument as A, JavaRef, JavaValue, Jvm};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        p: &JavaRef<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        let class = ctx
            ._definitions
            .classes
            .get("InvocationConsumerProbe")
            .unwrap()
            .class();
        ctx.vm
            .declared_method(class, &u(name), &u(desc))?
            .invoke_virtual(Some(p), args)
    }
    fn set_ref<'vm>(
        ctx: &JvmContext<'vm>,
        p: &JavaRef<'vm>,
        name: &str,
        value: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, ()> {
        let class = ctx
            ._definitions
            .classes
            .get("InvocationConsumerProbe")
            .unwrap()
            .class();
        let desc = if name == "failure" {
            "Ljava/lang/RuntimeException;"
        } else {
            "Ljava/lang/String;"
        };
        ctx.vm
            .declared_field(class, &u(name), &u(desc))?
            .set_reference(Some(p), value)
    }
    fn marks<'vm>(ctx: &JvmContext<'vm>, p: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(
                ctx._definitions
                    .classes
                    .get("InvocationConsumerProbe")
                    .unwrap()
                    .class(),
                &u("marks"),
                &u("I"),
            )?
            .get_int(Some(p))
    }
    fn reset<'vm>(ctx: &JvmContext<'vm>, p: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(
                ctx._definitions
                    .classes
                    .get("InvocationConsumerProbe")
                    .unwrap()
                    .class(),
                &u("marks"),
                &u("I"),
            )?
            .set_int(Some(p), 0)
    }
    fn text<'vm>(vm: &'vm Jvm, value: JavaValue<'vm>) -> java2rust_jvm::Result<'vm, String> {
        let reference = value.into_reference()?.expect("nonnull formatted result");
        Ok(String::from_utf16(&vm.string_units(&reference)?).unwrap())
    }
    fn interface<'vm>(
        vm: &'vm Jvm,
        owner: &str,
        p: &JavaRef<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        let class = vm.load_class(&u(owner), false)?;
        vm.declared_method(&class, &u(name), &u(desc))?
            .prepare_public_interface()?
            .invoke_interface(Some(p), args)
    }
    fn list<'vm>(
        vm: &'vm Jvm,
        values: &[Option<&JavaRef<'vm>>],
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let class = vm.load_class(&u("java.util.ArrayList"), false)?;
        let result = vm
            .declared_constructor(&class, &u("()V"))?
            .begin_birth()?
            .finish(&[])?;
        for value in values {
            interface(
                vm,
                "java.util.Collection",
                &result,
                "add",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(*value)],
            )?
            .into_boolean()?;
        }
        Ok(result)
    }
    fn get<'vm>(
        vm: &'vm Jvm,
        p: &JavaRef<'vm>,
        index: i32,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        interface(
            vm,
            "java.util.List",
            p,
            "get",
            "(I)Ljava/lang/Object;",
            &[A::Int(index)],
        )?
        .into_reference()
    }
    fn size<'vm>(vm: &'vm Jvm, p: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        interface(vm, "java.util.Collection", p, "size", "()I", &[])?.into_int()
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in ["InvocationConsumerProbe", "InvocationConsumerOracle"] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original algorithms absent from runtime CP"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let class = ctx
                ._definitions
                .classes
                .get("InvocationConsumerProbe")
                .unwrap()
                .class();
            let p = vm
                .declared_constructor(class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let alpha = vm.new_string(&u("alpha"))?;
            let beta = vm.new_string(&u("beta"))?;
            set_ref(ctx, &p, "left", Some(&alpha))?;
            set_ref(ctx, &p, "right", Some(&beta))?;
            println!(
                "format={}:{}",
                text(&vm, call(ctx, &p, "format", "()Ljava/lang/String;", &[])?)?,
                marks(ctx, &p)?
            );
            reset(ctx, &p)?;
            set_ref(ctx, &p, "left", None)?;
            set_ref(ctx, &p, "right", None)?;
            println!(
                "format-null={}:{}",
                text(&vm, call(ctx, &p, "format", "()Ljava/lang/String;", &[])?)?,
                marks(ctx, &p)?
            );
            reset(ctx, &p)?;
            set_ref(ctx, &p, "left", Some(&alpha))?;
            set_ref(ctx, &p, "right", Some(&beta))?;
            println!(
                "repeated={}:{}",
                text(&vm, call(ctx, &p, "repeated", "()Ljava/lang/String;", &[])?)?,
                marks(ctx, &p)?
            );
            reset(ctx, &p)?;
            println!(
                "twins={}:{}",
                text(&vm, call(ctx, &p, "twins", "()Ljava/lang/String;", &[])?)?,
                marks(ctx, &p)?
            );
            let exception_class = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&exception_class, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            set_ref(ctx, &p, "failure", Some(&failure))?;
            reset(ctx, &p)?;
            let caught = match call(ctx, &p, "format", "()Ljava/lang/String;", &[]) {
                Err(Error::Java(error)) => error,
                other => panic!("expected retained failure: {other:?}"),
            };
            println!(
                "throw={}:{}",
                vm.same(Some(&caught), Some(&failure))?,
                marks(ctx, &p)?
            );
            set_ref(ctx, &p, "failure", None)?;
            let integer_class = vm.load_class(&u("java.lang.Integer"), false)?;
            let wrong = vm
                .declared_method(&integer_class, &u("valueOf"), &u("(I)Ljava/lang/Integer;"))?
                .invoke_static(&[A::Int(7)])?
                .into_reference()?
                .unwrap();
            println!(
                "erased-integer={}",
                text(
                    &vm,
                    call(
                        ctx,
                        &p,
                        "erasedTail",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        &[A::Reference(Some(&wrong))]
                    )?
                )?
            );
            for name in ["assigned", "explicit"] {
                let caught = match call(
                    ctx,
                    &p,
                    name,
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                    &[A::Reference(Some(&wrong))],
                ) {
                    Err(Error::Java(error)) => error,
                    other => panic!("expected CCE: {other:?}"),
                };
                let actual = vm.class_name(&vm.class_of(&caught)?)?;
                assert_eq!(actual, u("java.lang.ClassCastException"));
                println!("{name}-integer={}", String::from_utf16(&actual).unwrap());
            }
            println!(
                "erased-null={}",
                text(
                    &vm,
                    call(
                        ctx,
                        &p,
                        "erasedTail",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        &[A::Reference(None)]
                    )?
                )?
            );
            println!(
                "assigned-null={}",
                call(
                    ctx,
                    &p,
                    "assigned",
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                    &[A::Reference(None)]
                )?
                .into_reference()?
                .is_none()
            );
            for (method, desc, tag, mutation) in [
                (
                    "rawList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    "list",
                    "view-mutation",
                ),
                (
                    "rawArrayList",
                    "(Ljava/util/ArrayList;)Ljava/util/Collection;",
                    "array",
                    "view-array-mutation",
                ),
            ] {
                let raw = list(&vm, &[Some(&wrong), Some(&alpha), None])?;
                let view = call(ctx, &p, method, desc, &[A::Reference(Some(&raw))])?
                    .into_reference()?
                    .expect("same header");
                println!(
                    "views-{tag}={}:{}:{}:{}:{}",
                    vm.same(Some(&view), Some(&raw))?,
                    vm.same(get(&vm, &view, 0)?.as_ref(), Some(&wrong))?,
                    vm.same(get(&vm, &view, 1)?.as_ref(), Some(&alpha))?,
                    get(&vm, &view, 2)?.is_none(),
                    size(&vm, &view)?
                );
                interface(
                    &vm,
                    "java.util.Collection",
                    &raw,
                    "add",
                    "(Ljava/lang/Object;)Z",
                    &[A::Reference(Some(&alpha))],
                )?
                .into_boolean()?;
                println!(
                    "{mutation}={}:{}",
                    size(&vm, &view)?,
                    vm.same(get(&vm, &view, 3)?.as_ref(), Some(&alpha))?
                );
            }
            println!(
                "views-null={}:{}",
                call(
                    ctx,
                    &p,
                    "rawList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    &[A::Reference(None)]
                )?
                .into_reference()?
                .is_none(),
                call(
                    ctx,
                    &p,
                    "rawArrayList",
                    "(Ljava/util/ArrayList;)Ljava/util/Collection;",
                    &[A::Reference(None)]
                )?
                .into_reference()?
                .is_none()
            );
            let equal = vm.new_string(&u("alpha"))?;
            let descriptor = "(Ljava/lang/String;Ljava/lang/String;)Z";
            println!(
                "negated-distinct={}:{}",
                call(
                    ctx,
                    &p,
                    "negated",
                    descriptor,
                    &[A::Reference(Some(&alpha)), A::Reference(Some(&equal))]
                )?
                .into_boolean()?,
                !vm.same(Some(&alpha), Some(&equal))?
            );
            println!(
                "negated-unequal={}",
                call(
                    ctx,
                    &p,
                    "negated",
                    descriptor,
                    &[A::Reference(Some(&alpha)), A::Reference(Some(&beta))]
                )?
                .into_boolean()?
            );
            println!(
                "negated-null-argument={}",
                call(
                    ctx,
                    &p,
                    "negated",
                    descriptor,
                    &[A::Reference(Some(&alpha)), A::Reference(None)]
                )?
                .into_boolean()?
            );
            let error = match call(
                ctx,
                &p,
                "negated",
                descriptor,
                &[A::Reference(None), A::Reference(Some(&alpha))],
            ) {
                Err(Error::Java(value)) => value,
                other => panic!("expected actual NPE: {other:?}"),
            };
            let actual = vm.class_name(&vm.class_of(&error)?)?;
            assert_eq!(actual, u("java.lang.NullPointerException"));
            println!(
                "negated-null-receiver={}",
                String::from_utf16(&actual).unwrap()
            );
            set_ref(ctx, &p, "left", Some(&alpha))?;
            set_ref(ctx, &p, "right", Some(&beta))?;
            reset(ctx, &p)?;
            println!(
                "negated-ordered={}:{}",
                call(ctx, &p, "negatedOrdered", "()Z", &[])?.into_boolean()?,
                marks(ctx, &p)?
            );
            set_ref(ctx, &p, "left", None)?;
            set_ref(ctx, &p, "right", Some(&alpha))?;
            reset(ctx, &p)?;
            let error = match call(ctx, &p, "negatedOrdered", "()Z", &[]) {
                Err(Error::Java(value)) => value,
                other => panic!("expected ordered NPE: {other:?}"),
            };
            let actual = vm.class_name(&vm.class_of(&error)?)?;
            assert_eq!(actual, u("java.lang.NullPointerException"));
            println!(
                "negated-ordered-null={}:{}",
                String::from_utf16(&actual).unwrap(),
                marks(ctx, &p)?
            );
            reset(ctx, &p)?;
            println!(
                "negated-lazy-skip={}:{}",
                call(ctx, &p, "negatedLazy", "(Z)Z", &[A::Boolean(true)])?.into_boolean()?,
                marks(ctx, &p)?
            );
            set_ref(ctx, &p, "left", Some(&alpha))?;
            set_ref(ctx, &p, "right", Some(&equal))?;
            reset(ctx, &p)?;
            println!(
                "negated-lazy-reached={}:{}",
                call(ctx, &p, "negatedLazy", "(Z)Z", &[A::Boolean(false)])?.into_boolean()?,
                marks(ctx, &p)?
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
