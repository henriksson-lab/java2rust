include!("component.rs");
mod probe_local {
    use super::with_selected_jvm_callbacks;
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm, Method};
    fn u(value: &str) -> Vec<u16> {
        value.encode_utf16().collect()
    }
    fn method<'vm>(
        vm: &'vm Jvm,
        class: &JavaClass<'vm>,
        name: &str,
        descriptor: &str,
    ) -> java2rust_jvm::Result<'vm, Method<'vm>> {
        vm.declared_method(class, &u(name), &u(descriptor))
    }
    fn object<'vm>(value: JavaValue<'vm>) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(value
            .into_reference()?
            .expect("nonnull arranged/observed result"))
    }
    fn failure<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, JavaValue<'vm>>,
        message: bool,
    ) -> java2rust_jvm::Result<'vm, String> {
        match result {
            Err(Error::Java(error)) => {
                let name = String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap();
                if message {
                    let text = vm.throwable_message(&error)?.expect("cast message");
                    Ok(format!(
                        "{name}:{}",
                        String::from_utf16(&vm.string_units(&text)?).unwrap()
                    ))
                } else {
                    Ok(name)
                }
            }
            Err(other) => Err(other),
            Ok(_) => panic!("missing expected Java exception"),
        }
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        assert!(
            matches!(
                vm.load_class(&u("ResultUseProbe"), false),
                Err(Error::Java(_))
            ),
            "original probe must be absent from runtime classpath"
        );
        assert!(
            matches!(
                vm.load_class(&u("ResultUseOracle"), false),
                Err(Error::Java(_))
            ),
            "oracle must be absent from runtime classpath"
        );
        with_selected_jvm_callbacks(&vm, |context| {
            let class = context
                ._definitions
                .classes
                .get("ResultUseProbe")
                .expect("owned probe")
                .class();
            let payload_class = context
                ._definitions
                .classes
                .get("SourcePayload")
                .expect("owned payload")
                .class();
            let probe = vm
                .declared_constructor(class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let payload = vm
                .declared_constructor(payload_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let raw_strings = method(&vm, class, "rawStrings", "()Ljava/util/List;")?;
            let raw_nodes = method(&vm, class, "rawNodes", "()Ljava/util/List;")?;
            let strings = object(raw_strings.invoke_virtual(Some(&probe), &[])?)?;
            let nodes = object(raw_nodes.invoke_virtual(Some(&probe), &[])?)?;
            let list = vm.load_class(&u("java.util.ArrayList"), false)?;
            let add = method(&vm, &list, "add", "(Ljava/lang/Object;)Z")?;
            let set = method(&vm, &list, "set", "(ILjava/lang/Object;)Ljava/lang/Object;")?;
            let clear = method(&vm, &list, "clear", "()V")?;
            let wide = method(&vm, class, "wide", "()Ljava/lang/Object;")?;
            let serial = method(&vm, class, "serial", "()Ljava/io/Serializable;")?;
            let narrow = method(&vm, class, "narrow", "()Ljava/lang/String;")?;
            let serial_same = method(&vm, class, "serialSame", "(Ljava/lang/Object;)Z")?;
            let same = method(&vm, class, "same", "(Ljava/lang/Object;)Z")?;
            let actual_class = method(&vm, class, "actualClass", "()Ljava/lang/Class;")?;
            let length = method(&vm, class, "length", "()I")?;
            let array = method(
                &vm,
                class,
                "array",
                "([Ljava/lang/String;)[Ljava/lang/String;",
            )?;
            let node = method(&vm, class, "node", "()LSourcePayload;")?;
            let node_class = method(&vm, class, "nodeClass", "()Ljava/lang/Class;")?;
            let node_array = method(
                &vm,
                class,
                "nodeArray",
                "([LSourcePayload;)[LSourcePayload;",
            )?;
            let store = method(&vm, class, "store", "([Ljava/lang/String;)V")?;
            let first = vm.new_string(&u("alpha"))?;
            add.invoke_virtual(Some(&strings), &[A::Reference(Some(&first))])?
                .into_boolean()?;
            add.invoke_virtual(Some(&nodes), &[A::Reference(Some(&payload))])?
                .into_boolean()?;
            let kept = object(wide.invoke_virtual(Some(&probe), &[])?)?;
            let serial_ref = serial.invoke_virtual(Some(&probe), &[])?.into_reference()?;
            let narrow_ref = narrow.invoke_virtual(Some(&probe), &[])?.into_reference()?;
            println!(
                "valid={}:{}:{}:{}:{}",
                vm.same(Some(&kept), Some(&first))?,
                vm.same(serial_ref.as_ref(), Some(&first))?,
                vm.same(narrow_ref.as_ref(), Some(&first))?,
                length.invoke_virtual(Some(&probe), &[])?.into_int()?,
                same.invoke_virtual(Some(&probe), &[A::Reference(Some(&first))])?
                    .into_boolean()?
            );
            let string_class = vm.load_class(&u("java.lang.String"), false)?;
            let observed_class = actual_class
                .invoke_virtual(Some(&probe), &[])?
                .into_reference()?;
            println!(
                "getClass={}",
                vm.same(observed_class.as_ref(), Some(string_class.as_reference()))?
            );
            let seed = vm.new_object_array(&string_class, 2, None)?;
            let result = object(array.invoke_virtual(Some(&probe), &[A::Reference(Some(&seed))])?)?;
            let entry = vm.object_array_get(Some(&result), 0)?;
            println!(
                "string-array={}:{}:{}",
                vm.same(Some(&result), Some(&seed))?,
                vm.same(entry.as_ref(), Some(&first))?,
                vm.object_array_get(Some(&result), 1)?.is_none()
            );
            let short_seed = vm.new_object_array(&string_class, 0, None)?;
            let fresh =
                object(array.invoke_virtual(Some(&probe), &[A::Reference(Some(&short_seed))])?)?;
            println!(
                "string-array-new={}:{}:{}",
                vm.same(Some(&fresh), Some(&short_seed))?,
                vm.same(vm.object_array_get(Some(&fresh), 0)?.as_ref(), Some(&first))?,
                vm.array_length(Some(&fresh))?
            );
            let node_ref = object(node.invoke_virtual(Some(&probe), &[])?)?;
            println!(
                "node={}:{}",
                vm.same(Some(&node_ref), Some(&payload))?,
                vm.same(
                    Some(vm.class_of(&node_ref)?.as_reference()),
                    Some(payload_class.as_reference())
                )?
            );
            println!(
                "node-class={}",
                vm.same(
                    node_class
                        .invoke_virtual(Some(&probe), &[])?
                        .into_reference()?
                        .as_ref(),
                    Some(payload_class.as_reference())
                )?
            );
            let node_seed = vm.new_object_array(payload_class, 2, None)?;
            let node_result = object(
                node_array.invoke_virtual(Some(&probe), &[A::Reference(Some(&node_seed))])?,
            )?;
            println!(
                "node-array={}:{}:{}",
                vm.same(Some(&node_result), Some(&node_seed))?,
                vm.same(
                    vm.object_array_get(Some(&node_result), 0)?.as_ref(),
                    Some(&payload)
                )?,
                vm.object_array_get(Some(&node_result), 1)?.is_none()
            );
            let second = vm.new_string(&u("second"))?;
            set.invoke_virtual(Some(&strings), &[A::Int(0), A::Reference(Some(&second))])?;
            println!(
                "live-replacement={}:{}",
                vm.same(
                    narrow
                        .invoke_virtual(Some(&probe), &[])?
                        .into_reference()?
                        .as_ref(),
                    Some(&second)
                )?,
                vm.same(Some(&kept), Some(&first))?
            );
            set.invoke_virtual(Some(&strings), &[A::Int(0), A::Reference(None)])?;
            set.invoke_virtual(Some(&nodes), &[A::Int(0), A::Reference(None)])?;
            println!(
                "null={}:{}:{}:{}",
                wide.invoke_virtual(Some(&probe), &[])?
                    .into_reference()?
                    .is_none(),
                serial
                    .invoke_virtual(Some(&probe), &[])?
                    .into_reference()?
                    .is_none(),
                narrow
                    .invoke_virtual(Some(&probe), &[])?
                    .into_reference()?
                    .is_none(),
                node.invoke_virtual(Some(&probe), &[])?
                    .into_reference()?
                    .is_none()
            );
            println!(
                "null-length={}",
                failure(&vm, length.invoke_virtual(Some(&probe), &[]), false)?
            );
            println!(
                "null-store={}",
                failure(
                    &vm,
                    store.invoke_virtual(Some(&probe), &[A::Reference(None)]),
                    false
                )?
            );
            let integer_class = vm.load_class(&u("java.lang.Integer"), false)?;
            let wrong = object(
                method(&vm, &integer_class, "valueOf", "(I)Ljava/lang/Integer;")?
                    .invoke_static(&[A::Int(42)])?,
            )?;
            set.invoke_virtual(Some(&strings), &[A::Int(0), A::Reference(Some(&wrong))])?;
            set.invoke_virtual(Some(&nodes), &[A::Int(0), A::Reference(Some(&wrong))])?;
            println!(
                "wide-wrong={}:{}",
                vm.same(
                    wide.invoke_virtual(Some(&probe), &[])?
                        .into_reference()?
                        .as_ref(),
                    Some(&wrong)
                )?,
                vm.same(
                    serial
                        .invoke_virtual(Some(&probe), &[])?
                        .into_reference()?
                        .as_ref(),
                    Some(&wrong)
                )?
            );
            println!(
                "wrong-equality={}",
                same.invoke_virtual(Some(&probe), &[A::Reference(Some(&wrong))])?
                    .into_boolean()?
            );
            println!(
                "serial-local={}",
                serial_same
                    .invoke_virtual(Some(&probe), &[A::Reference(Some(&wrong))])?
                    .into_boolean()?
            );
            set.invoke_virtual(Some(&strings), &[A::Int(0), A::Reference(Some(&payload))])?;
            println!(
                "nonserial-local={}",
                failure(
                    &vm,
                    serial_same.invoke_virtual(Some(&probe), &[A::Reference(Some(&payload))]),
                    false
                )?
            );
            set.invoke_virtual(Some(&strings), &[A::Int(0), A::Reference(Some(&wrong))])?;
            println!(
                "wrong-string={}",
                failure(&vm, narrow.invoke_virtual(Some(&probe), &[]), true)?
            );
            println!(
                "wrong-class={}",
                failure(&vm, actual_class.invoke_virtual(Some(&probe), &[]), false)?
            );
            println!(
                "wrong-length={}",
                failure(&vm, length.invoke_virtual(Some(&probe), &[]), false)?
            );
            println!(
                "wrong-store={}",
                failure(
                    &vm,
                    store.invoke_virtual(Some(&probe), &[A::Reference(None)]),
                    false
                )?
            );
            println!(
                "wrong-node={}",
                failure(&vm, node.invoke_virtual(Some(&probe), &[]), false)?
            );
            println!(
                "wrong-node-class={}",
                failure(&vm, node_class.invoke_virtual(Some(&probe), &[]), false)?
            );
            println!(
                "wrong-string-array={}",
                failure(
                    &vm,
                    array.invoke_virtual(Some(&probe), &[A::Reference(Some(&short_seed))]),
                    false
                )?
            );
            let empty_nodes = vm.new_object_array(payload_class, 0, None)?;
            println!(
                "wrong-node-array={}",
                failure(
                    &vm,
                    node_array.invoke_virtual(Some(&probe), &[A::Reference(Some(&empty_nodes))]),
                    false
                )?
            );
            println!(
                "arrays-null-seed={}",
                failure(
                    &vm,
                    array.invoke_virtual(Some(&probe), &[A::Reference(None)]),
                    false
                )?
            );
            clear.invoke_virtual(Some(&strings), &[])?.into_void()?;
            clear.invoke_virtual(Some(&nodes), &[])?.into_void()?;
            println!(
                "empty-arrays={}:{}",
                vm.same(
                    array
                        .invoke_virtual(Some(&probe), &[A::Reference(Some(&short_seed))])?
                        .into_reference()?
                        .as_ref(),
                    Some(&short_seed)
                )?,
                vm.same(
                    node_array
                        .invoke_virtual(Some(&probe), &[A::Reference(Some(&empty_nodes))])?
                        .into_reference()?
                        .as_ref(),
                    Some(&empty_nodes)
                )?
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
