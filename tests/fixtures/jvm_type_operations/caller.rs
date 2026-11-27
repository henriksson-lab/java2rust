include!("component.rs");
mod probe_local {
    use super::with_selected_jvm_callbacks;
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }
    fn call<'vm>(
        vm: &'vm Jvm,
        class: &JavaClass<'vm>,
        receiver: &JavaRef<'vm>,
        name: &str,
        descriptor: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        vm.declared_method(class, &u(name), &u(descriptor))?
            .invoke_virtual(Some(receiver), args)
    }
    fn object<'vm>(value: JavaValue<'vm>) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(value.into_reference()?.expect("nonnull observed header"))
    }
    fn failure<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, JavaValue<'vm>>,
    ) -> java2rust_jvm::Result<'vm, String> {
        match result {
            Err(Error::Java(error)) => {
                Ok(String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap())
            }
            Err(other) => Err(other),
            Ok(_) => panic!("missing expected Java exception"),
        }
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in ["TypeOperationProbe", "TypeOperationOracle", "SourcePayload"] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original/oracle classes absent from runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |context| {
            let class = context
                ._definitions
                .classes
                .get("TypeOperationProbe")
                .unwrap()
                .class();
            let payload_class = context
                ._definitions
                .classes
                .get("SourcePayload")
                .unwrap()
                .class();
            let shadow_class = context._definitions.classes.get("String").unwrap().class();
            let counter = context
                ._definitions
                .classes
                .get("CastCounter")
                .unwrap()
                .class();
            let initialized = vm.declared_field(counter, &u("initialized"), &u("I"))?;
            let operand = vm.declared_field(counter, &u("operand"), &u("I"))?;
            let next = vm.declared_field(counter, &u("next"), &u("I"))?;
            let probe = vm
                .declared_constructor(class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let integer = vm.load_class(&u("java.lang.Integer"), false)?;
            let wrong = object(
                vm.declared_method(&integer, &u("valueOf"), &u("(I)Ljava/lang/Integer;"))?
                    .invoke_static(&[A::Int(42)])?,
            )?;
            println!("init-before={}", initialized.get_static()?.into_int()?);
            let null_cast = call(
                &vm,
                class,
                &probe,
                "cast",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(None)],
            )?
            .into_reference()?;
            let is_null = call(
                &vm,
                class,
                &probe,
                "is",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(None)],
            )?
            .into_boolean()?;
            let face_null = call(
                &vm,
                class,
                &probe,
                "face",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(None)],
            )?
            .into_boolean()?;
            println!("null={}:{}:{}", null_cast.is_none(), is_null, face_null);
            let is_wrong = call(
                &vm,
                class,
                &probe,
                "is",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&wrong))],
            )?
            .into_boolean()?;
            let face_wrong = call(
                &vm,
                class,
                &probe,
                "face",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&wrong))],
            )?
            .into_boolean()?;
            println!("wrong-predicate={}:{}", is_wrong, face_wrong);
            operand.set_static(A::Int(0))?;
            next.set_static(A::Int(0))?;
            let error = failure(
                &vm,
                call(
                    &vm,
                    class,
                    &probe,
                    "ordered",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    &[A::Reference(Some(&wrong))],
                ),
            )?;
            println!(
                "wrong-order={}:{}:{}",
                error,
                operand.get_static()?.into_int()?,
                next.get_static()?.into_int()?
            );
            operand.set_static(A::Int(0))?;
            next.set_static(A::Int(0))?;
            let absent = call(
                &vm,
                class,
                &probe,
                "ordered",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(None)],
            )?
            .into_reference()?;
            println!(
                "null-order={}:{}:{}",
                absent.is_none(),
                operand.get_static()?.into_int()?,
                next.get_static()?.into_int()?
            );
            println!(
                "init-after-checks={}",
                initialized.get_static()?.into_int()?
            );
            let payload = vm
                .declared_constructor(payload_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            println!("active-init={}", initialized.get_static()?.into_int()?);
            let cast = object(call(
                &vm,
                class,
                &probe,
                "cast",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&payload))],
            )?)?;
            let is_payload = call(
                &vm,
                class,
                &probe,
                "is",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&payload))],
            )?
            .into_boolean()?;
            let face_payload = call(
                &vm,
                class,
                &probe,
                "face",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&payload))],
            )?
            .into_boolean()?;
            println!(
                "source={}:{}:{}",
                vm.same(Some(&cast), Some(&payload))?,
                is_payload,
                face_payload
            );
            operand.set_static(A::Int(0))?;
            next.set_static(A::Int(0))?;
            let ordered = object(call(
                &vm,
                class,
                &probe,
                "ordered",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&payload))],
            )?)?;
            println!(
                "valid-order={}:{}:{}",
                vm.same(Some(&ordered), Some(&payload))?,
                operand.get_static()?.into_int()?,
                next.get_static()?.into_int()?
            );
            for (label, value) in [
                ("guard-null", None),
                ("guard-wrong", Some(&wrong)),
                ("guard-source", Some(&payload)),
            ] {
                operand.set_static(A::Int(0))?;
                next.set_static(A::Int(0))?;
                let guarded = call(
                    &vm,
                    class,
                    &probe,
                    "guarded",
                    "(Ljava/lang/Object;)Z",
                    &[A::Reference(value)],
                )?
                .into_boolean()?;
                println!("{label}={}:{}", guarded, operand.get_static()?.into_int()?);
            }
            let key = payload_class.as_reference();
            let map = object(call(&vm, class, &probe, "raw", "()Ljava/util/Map;", &[])?)?;
            let map_class = vm.load_class(&u("java.util.HashMap"), false)?;
            let put = vm.declared_method(
                &map_class,
                &u("put"),
                &u("(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"),
            )?;
            let map_null = call(
                &vm,
                class,
                &probe,
                "converter",
                "(Ljava/lang/Class;)Ljava/lang/Object;",
                &[A::Reference(Some(key))],
            )?
            .into_reference()?;
            println!("map-null={}", map_null.is_none());
            put.invoke_virtual(
                Some(&map),
                &[A::Reference(Some(key)), A::Reference(Some(&payload))],
            )?
            .into_reference()?;
            let value = object(call(
                &vm,
                class,
                &probe,
                "converter",
                "(Ljava/lang/Class;)Ljava/lang/Object;",
                &[A::Reference(Some(key))],
            )?)?;
            println!("map-source={}", vm.same(Some(&value), Some(&payload))?);
            put.invoke_virtual(
                Some(&map),
                &[A::Reference(Some(key)), A::Reference(Some(&wrong))],
            )?
            .into_reference()?;
            println!(
                "map-wrong={}",
                failure(
                    &vm,
                    call(
                        &vm,
                        class,
                        &probe,
                        "converter",
                        "(Ljava/lang/Class;)Ljava/lang/Object;",
                        &[A::Reference(Some(key))]
                    )
                )?
            );
            let text = vm.new_string(&u("literal"))?;
            let shadow = vm
                .declared_constructor(shadow_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let actual_shadow = object(call(
                &vm,
                class,
                &probe,
                "shadow",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&shadow))],
            )?)?;
            let actual_jdk = object(call(
                &vm,
                class,
                &probe,
                "jdk",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&text))],
            )?)?;
            println!(
                "shadow={}:{}",
                vm.same(Some(&actual_shadow), Some(&shadow))?,
                vm.same(Some(&actual_jdk), Some(&text))?
            );
            let wrong_shadow = failure(
                &vm,
                call(
                    &vm,
                    class,
                    &probe,
                    "shadow",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    &[A::Reference(Some(&text))],
                ),
            )?;
            let wrong_jdk = failure(
                &vm,
                call(
                    &vm,
                    class,
                    &probe,
                    "jdk",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    &[A::Reference(Some(&shadow))],
                ),
            )?;
            println!("shadow-wrong={}:{}", wrong_shadow, wrong_jdk);
            let identity_wrong = object(call(
                &vm,
                class,
                &probe,
                "identity",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&wrong))],
            )?)?;
            let identity_payload = object(call(
                &vm,
                class,
                &probe,
                "identity",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(&payload))],
            )?)?;
            let identity_null = call(
                &vm,
                class,
                &probe,
                "identity",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(None)],
            )?
            .into_reference()?;
            println!(
                "identity={}:{}:{}",
                vm.same(Some(&identity_wrong), Some(&wrong))?,
                vm.same(Some(&identity_payload), Some(&payload))?,
                identity_null.is_none()
            );
            let actual_type = object(call(
                &vm,
                class,
                &probe,
                "type",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[A::Reference(Some(key))],
            )?)?;
            let saved_before = object(call(
                &vm,
                class,
                &probe,
                "saved",
                "()Ljava/lang/Class;",
                &[],
            )?)?;
            let type_error = failure(
                &vm,
                call(
                    &vm,
                    class,
                    &probe,
                    "type",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    &[A::Reference(Some(&wrong))],
                ),
            )?;
            let saved_after = object(call(
                &vm,
                class,
                &probe,
                "saved",
                "()Ljava/lang/Class;",
                &[],
            )?)?;
            println!(
                "class={}:{}:{}:{}",
                vm.same(Some(&actual_type), Some(key))?,
                vm.same(Some(&saved_before), Some(key))?,
                type_error,
                vm.same(Some(&saved_after), Some(key))?
            );
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run()
}
