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
            .expect("actual Source definition")
            .class()
    }
    fn get<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        desc: &str,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        ctx.vm
            .declared_method(
                class(ctx, "org.apache.commons.cli.Option"),
                &u(name),
                &u(desc),
            )?
            .invoke_virtual(Some(object), &[])?
            .into_reference()
    }
    fn converter_header<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        ctx.vm
            .declared_field(
                class(ctx, "org.apache.commons.cli.Option"),
                &u("converter"),
                &u("Lorg/apache/commons/cli/Converter;"),
            )?
            .get_reference(Some(object))
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for binary in [
            "org.apache.commons.cli.Option",
            "org.apache.commons.cli.DefaultParser",
            "org.apache.commons.cli.CloneNegativeOracle",
        ] {
            assert!(matches!(
                vm.load_class(&u(binary), false),
                Err(Error::Java(_))
            ));
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let option = class(ctx, "org.apache.commons.cli.Option");
            let builder_class = class(ctx, "org.apache.commons.cli.Option$Builder");
            let opt = vm.new_string(&u("copy"))?;
            let builder = vm
                .declared_method(
                    option,
                    &u("builder"),
                    &u("(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;"),
                )?
                .invoke_static(&[A::Reference(Some(&opt))])?
                .into_reference()?
                .unwrap();
            vm.declared_method(
                builder_class,
                &u("deprecated"),
                &u("()Lorg/apache/commons/cli/Option$Builder;"),
            )?
            .invoke_virtual(Some(&builder), &[])?
            .into_reference()?;
            let integer = vm.load_class(&u("java.lang.Integer"), false)?;
            vm.declared_method(
                builder_class,
                &u("type"),
                &u("(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;"),
            )?
            .invoke_virtual(
                Some(&builder),
                &[A::Reference(Some(integer.as_reference()))],
            )?
            .into_reference()?;
            let source = vm
                .declared_method(
                    builder_class,
                    &u("build"),
                    &u("()Lorg/apache/commons/cli/Option;"),
                )?
                .invoke_virtual(Some(&builder), &[])?
                .into_reference()?
                .unwrap();
            let original = get(ctx, &source, "getValuesList", "()Ljava/util/List;")?.unwrap();
            let array_list = vm.load_class(&u("java.util.ArrayList"), false)?;
            let add = vm.declared_method(&array_list, &u("add"), &u("(Ljava/lang/Object;)Z"))?;
            let size = vm.declared_method(&array_list, &u("size"), &u("()I"))?;
            let element =
                vm.declared_method(&array_list, &u("get"), &u("(I)Ljava/lang/Object;"))?;
            let retained = vm.new_string(&u("retained"))?;
            add.invoke_virtual(Some(&original), &[A::Reference(Some(&retained))])?
                .into_boolean()?;
            let copy = vm
                .declared_method(option, &u("clone"), &u("()Ljava/lang/Object;"))?
                .invoke_virtual(Some(&source), &[])?
                .into_reference()?
                .unwrap();
            let copied = get(ctx, &copy, "getValuesList", "()Ljava/util/List;")?.unwrap();
            assert!(
                converter_header(ctx, &source)?.is_none(),
                "null converter data observation; no TypeHandler fallback invoked"
            );
            let a = vm.class_of(&source)?;
            let b = vm.class_of(&copy)?;
            println!(
                "clone={}:{}:{}:{}:{}:{}:{}:{}",
                !vm.same(Some(&source), Some(&copy))?,
                vm.same(Some(a.as_reference()), Some(b.as_reference()))?,
                !vm.same(Some(&original), Some(&copied))?,
                vm.same(
                    element
                        .invoke_virtual(Some(&copied), &[A::Int(0)])?
                        .into_reference()?
                        .as_ref(),
                    Some(&retained)
                )?,
                vm.same(
                    converter_header(ctx, &copy)?.as_ref(),
                    converter_header(ctx, &source)?.as_ref()
                )?,
                vm.same(
                    get(
                        ctx,
                        &copy,
                        "getDeprecated",
                        "()Lorg/apache/commons/cli/DeprecatedAttributes;"
                    )?
                    .as_ref(),
                    get(
                        ctx,
                        &source,
                        "getDeprecated",
                        "()Lorg/apache/commons/cli/DeprecatedAttributes;"
                    )?
                    .as_ref()
                )?,
                vm.same(
                    get(ctx, &copy, "getType", "()Ljava/lang/Object;")?.as_ref(),
                    Some(integer.as_reference())
                )?,
                converter_header(ctx, &copy)?.is_none()
            );
            add.invoke_virtual(Some(&copied), &[A::Reference(None)])?
                .into_boolean()?;
            println!(
                "copy-list={}:{}:{}",
                size.invoke_virtual(Some(&original), &[])?.into_int()?,
                size.invoke_virtual(Some(&copied), &[])?.into_int()?,
                element
                    .invoke_virtual(Some(&copied), &[A::Int(1)])?
                    .into_reference()?
                    .is_none()
            );
            let next = vm.new_string(&u("source-only"))?;
            add.invoke_virtual(Some(&original), &[A::Reference(Some(&next))])?
                .into_boolean()?;
            println!(
                "source-list={}:{}:{}",
                size.invoke_virtual(Some(&original), &[])?.into_int()?,
                size.invoke_virtual(Some(&copied), &[])?.into_int()?,
                vm.same(
                    element
                        .invoke_virtual(Some(&copied), &[A::Int(0)])?
                        .into_reference()?
                        .as_ref(),
                    Some(&retained)
                )?
            );
            let parser_class = class(ctx, "org.apache.commons.cli.DefaultParser");
            let parser = vm
                .declared_constructor(parser_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let negative = vm.declared_method(
                parser_class,
                &u("isNegativeNumber"),
                &u("(Ljava/lang/String;)Z"),
            )?;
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
                let text = sample.map(|s| vm.new_string(&u(s))).transpose()?;
                let outcome =
                    match negative.invoke_virtual(Some(&parser), &[A::Reference(text.as_ref())]) {
                        Ok(value) => value.into_boolean()?.to_string(),
                        Err(Error::Java(error)) => {
                            String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap()
                        }
                        Err(error) => return Err(error),
                    };
                println!("negative-{index}={outcome}");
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
