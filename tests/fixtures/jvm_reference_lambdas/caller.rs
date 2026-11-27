include!("component.rs");
mod probe_local {
    use super::{JvmContext, with_selected_jvm_callbacks};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get("refprobe.ReferenceProbe")
            .unwrap()
            .class()
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm
            .declared_method(class(ctx), &u(name), &u(desc))?
            .invoke_static(args)
    }
    fn count<'vm>(ctx: &JvmContext<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx), &u("calls"), &u("I"))?
            .get_static()?
            .into_int()
    }
    fn text<'vm>(vm: &'vm Jvm, value: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, String> {
        Ok(String::from_utf16(&vm.string_units(value)?).unwrap())
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for binary in [
            "refprobe.ReferenceProbe",
            "refprobe.ReferenceOp",
            "refprobe.ReferenceLambdaOracle",
        ] {
            assert!(matches!(
                vm.load_class(&u(binary), false),
                Err(Error::Java(_))
            ));
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let normal = vm
                .declared_field(class(ctx), &u("NORMAL"), &u("Lrefprobe/ReferenceOp;"))?
                .get_static()?
                .into_reference()?;
            println!("creation={}:{}", normal.is_some(), count(ctx)?);
            let unchanged = vm.new_string(&u("kept"))?;
            let result = call(
                ctx,
                "invoke",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[A::Reference(Some(&unchanged))],
            )?
            .into_reference()?;
            println!(
                "identity={}:{}",
                vm.same(result.as_ref(), Some(&unchanged))?,
                count(ctx)?
            );
            let input = vm.new_string(&u(" value "))?;
            let result = call(
                ctx,
                "invoke",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[A::Reference(Some(&input))],
            )?
            .into_reference()?
            .unwrap();
            println!("trim={}:{}", text(&vm, &result)?, count(ctx)?);
            let result = call(
                ctx,
                "invoke",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[A::Reference(None)],
            )?
            .into_reference()?;
            println!("null={}:{}", result.is_none(), count(ctx)?);
            println!(
                "supplier={}",
                call(ctx, "nullable", "()Ljava/lang/Object;", &[])?
                    .into_reference()?
                    .is_none()
            );
            let named = call(ctx, "named", "()Ljava/lang/String;", &[])?
                .into_reference()?
                .unwrap();
            println!("named={}", text(&vm, &named)?);
            let identity = vm.new_string(&u("identity"))?;
            let preserved = call(ctx, "identity", "(Ljava/lang/String;)Ljava/lang/Object;", &[A::Reference(Some(&identity))])?.into_reference()?;
            println!("fieldIdentity={}", vm.same(preserved.as_ref(), Some(&identity))?);
            let null = call(ctx, "identity", "(Ljava/lang/String;)Ljava/lang/Object;", &[A::Reference(None)])?.into_reference()?;
            println!("fieldIdentityNull={}", null.is_none());
            let failure = vm.new_string(&u("failure"))?;
            let error = match call(
                ctx,
                "fail",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[A::Reference(Some(&failure))],
            ) {
                Err(Error::Java(error)) => error,
                Err(error) => return Err(error),
                Ok(_) => panic!("throw-only Source lambda returned"),
            };
            assert_eq!(
                String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap(),
                "java.lang.IllegalArgumentException"
            );
            let message = vm.throwable_message(&error)?.unwrap();
            println!("failure={}:{}", text(&vm, &message)?, count(ctx)?);
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run()
}
