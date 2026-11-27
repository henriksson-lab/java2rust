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
            .expect("owned source definition")
            .class()
    }
    fn static_int<'vm>(ctx: &JvmContext<'vm>, name: &str) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, "ConstructorTrace"), &u(name), &u("I"))?
            .get_static()?
            .into_int()
    }
    fn set_int<'vm>(
        ctx: &JvmContext<'vm>,
        name: &str,
        value: i32,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx, "ConstructorTrace"), &u(name), &u("I"))?
            .set_static(A::Int(value))
    }
    fn reference<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        receiver: Option<&JavaRef<'vm>>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        let field = ctx
            .vm
            .declared_field(class(ctx, owner), &u(name), &u("Ljava/lang/Object;"))?;
        if receiver.is_none() {
            field.get_static()?.into_reference()
        } else {
            field.get_reference(receiver)
        }
    }
    fn int<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        receiver: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(name), &u("I"))?
            .get_int(Some(receiver))
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "ConstructorTrace",
            "ConstructorBase",
            "ConstructorProbe",
            "ConstructorArgumentOracle",
        ] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original algorithms absent from runtime CP"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let object_class = vm.load_class(&u("java.lang.Object"), false)?;
            let input = vm
                .declared_constructor(&object_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let ctor = vm.declared_constructor(
                class(ctx, "ConstructorProbe"),
                &u("(Ljava/lang/Object;)V"),
            )?;
            set_int(ctx, "marks", 0)?;
            set_int(ctx, "stop", 0)?;
            let first = ctor.begin_birth()?.finish(&[A::Reference(Some(&input))])?;
            println!("success-trace={}", static_int(ctx, "marks")?);
            println!(
                "success-fields={}:{}:{}",
                int(ctx, "ConstructorBase", &first, "value")?,
                int(ctx, "ConstructorBase", &first, "initialized")?,
                int(ctx, "ConstructorProbe", &first, "derived")?
            );
            println!(
                "success-alias={}:{}:{}",
                vm.same(
                    reference(ctx, "ConstructorBase", Some(&first), "base")?.as_ref(),
                    Some(&input)
                )?,
                vm.same(
                    reference(ctx, "ConstructorProbe", Some(&first), "own")?.as_ref(),
                    Some(&input)
                )?,
                vm.same(
                    reference(ctx, "ConstructorTrace", None, "escaped")?.as_ref(),
                    Some(&first)
                )?
            );
            set_int(ctx, "marks", 0)?;
            let second = vm
                .declared_constructor(class(ctx, "ConstructorProbe"), &u("(ILjava/lang/Object;)V"))?
                .begin_birth()?
                .finish(&[A::Int(11), A::Reference(Some(&input))])?;
            let alias = vm.same(
                reference(ctx, "ConstructorBase", Some(&second), "base")?.as_ref(),
                Some(&input),
            )? && vm.same(
                reference(ctx, "ConstructorProbe", Some(&second), "own")?.as_ref(),
                Some(&input),
            )?;
            println!(
                "fresh={}:{}:{}:{}",
                !vm.same(Some(&first), Some(&second))?,
                alias,
                static_int(ctx, "marks")?,
                int(ctx, "ConstructorBase", &second, "value")?
            );
            let failure_class = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&failure_class, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            vm.declared_field(
                class(ctx, "ConstructorTrace"),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?
            .set_static(A::Reference(Some(&failure)))?;
            for stage in [1, 2, 3, 4, 8, 5, 9, 6, 7] {
                set_int(ctx, "marks", 0)?;
                set_int(ctx, "stop", stage)?;
                vm.declared_field(
                    class(ctx, "ConstructorTrace"),
                    &u("escaped"),
                    &u("Ljava/lang/Object;"),
                )?
                .set_static(A::Reference(None))?;
                let caught = match ctor.begin_birth()?.finish(&[A::Reference(Some(&input))]) {
                    Err(Error::Java(value)) => value,
                    other => panic!("expected actual retained Java Throwable: {other:?}"),
                };
                let same = vm.same(Some(&caught), Some(&failure))?;
                let marks = static_int(ctx, "marks")?;
                let escaped = reference(ctx, "ConstructorTrace", None, "escaped")?;
                if let Some(escaped) = escaped {
                    println!(
                        "fail-{}={}:{}:true:{}:{}:{}:{}:{}",
                        stage,
                        same,
                        marks,
                        int(ctx, "ConstructorBase", &escaped, "value")?,
                        int(ctx, "ConstructorBase", &escaped, "initialized")?,
                        int(ctx, "ConstructorProbe", &escaped, "derived")?,
                        vm.same(
                            reference(ctx, "ConstructorBase", Some(&escaped), "base")?.as_ref(),
                            Some(&input)
                        )?,
                        reference(ctx, "ConstructorProbe", Some(&escaped), "own")?.is_none()
                    );
                } else {
                    println!("fail-{}={}:{}:false", stage, same, marks);
                }
            }
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run();
}
