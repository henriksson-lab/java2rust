include!("component.rs");
mod probe_local {
    use super::{JvmContext, with_selected_jvm_callbacks};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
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
    fn new<'vm>(ctx: &JvmContext<'vm>, name: &str) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        ctx.vm
            .declared_constructor(class(ctx, name), &u("()V"))?
            .begin_birth()?
            .finish(&[])
    }
    fn object<'vm>(v: JavaValue<'vm>) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(v.into_reference()?
            .expect("nonnull observer arrangement/result"))
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        receiver: &JavaRef<'vm>,
        name: &str,
        descriptor: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm
            .declared_method(
                class(ctx, "GenericAdaptationProbe"),
                &u(name),
                &u(descriptor),
            )?
            .invoke_virtual(Some(receiver), args)
    }
    fn list<'vm>(
        ctx: &JvmContext<'vm>,
        values: &[Option<&JavaRef<'vm>>],
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let c = ctx.vm.load_class(&u("java.util.ArrayList"), false)?;
        let list = ctx
            .vm
            .declared_constructor(&c, &u("()V"))?
            .begin_birth()?
            .finish(&[])?;
        let add = ctx
            .vm
            .declared_method(&c, &u("add"), &u("(Ljava/lang/Object;)Z"))?;
        for v in values {
            add.invoke_virtual(Some(&list), &[A::Reference(*v)])?
                .into_boolean()?;
        }
        Ok(list)
    }
    fn invoke<'vm>(
        vm: &'vm Jvm,
        owner: &str,
        receiver: &JavaRef<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        let c = vm.load_class(&u(owner), false)?;
        let method = vm.declared_method(&c, &u(name), &u(desc))?;
        if matches!(
            owner,
            "java.util.List" | "java.util.Collection" | "java.util.Map"
        ) {
            method
                .prepare_public_interface()?
                .invoke_interface(Some(receiver), args)
        } else {
            method.invoke_virtual(Some(receiver), args)
        }
    }
    fn get<'vm>(
        vm: &'vm Jvm,
        list: &JavaRef<'vm>,
        index: i32,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        invoke(
            vm,
            "java.util.List",
            list,
            "get",
            "(I)Ljava/lang/Object;",
            &[A::Int(index)],
        )?
        .into_reference()
    }
    fn size<'vm>(vm: &'vm Jvm, value: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        invoke(vm, "java.util.Collection", value, "size", "()I", &[])?.into_int()
    }
    fn contains<'vm>(
        vm: &'vm Jvm,
        value: &JavaRef<'vm>,
        item: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, bool> {
        invoke(
            vm,
            "java.util.Collection",
            value,
            "contains",
            "(Ljava/lang/Object;)Z",
            &[A::Reference(item)],
        )?
        .into_boolean()
    }
    fn int<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        value: &JavaRef<'vm>,
        field: &str,
    ) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(field), &u("I"))?
            .get_int(Some(value))
    }
    fn set_int<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        value: &JavaRef<'vm>,
        field: &str,
        n: i32,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(field), &u("I"))?
            .set_int(Some(value), n)
    }
    fn error<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, JavaValue<'vm>>,
        expected: &str,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        match result {
            Err(Error::Java(e)) => {
                assert_eq!(vm.class_name(&vm.class_of(&e)?)?, u(expected));
                Ok(e)
            }
            Err(other) => Err(other),
            Ok(_) => panic!("expected Java exception"),
        }
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "GenericAdaptationProbe",
            "GenericAdaptationOracle",
            "SourceItem",
        ] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original algorithms absent from runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let p = new(ctx, "GenericAdaptationProbe")?;
            let text = vm.new_string(&u("alpha"))?;
            let input = list(ctx, &[Some(&text), None])?;
            let copied = object(call(
                ctx,
                &p,
                "strings",
                "(Ljava/util/Collection;)Ljava/util/List;",
                &[A::Reference(Some(&input))],
            )?)?;
            let first = get(&vm, &copied, 0)?;
            let second = get(&vm, &copied, 1)?;
            println!(
                "strings={}:{}:{}:{}",
                !vm.same(Some(&copied), Some(&input))?,
                vm.same(first.as_ref(), Some(&text))?,
                second.is_none(),
                size(&vm, &copied)?
            );
            invoke(&vm, "java.util.List", &input, "clear", "()V", &[])?;
            println!("copy-independent={}", size(&vm, &copied)?);
            let item = new(ctx, "SourceItem")?;
            set_int(ctx, "SourceItem", &item, "value", 7)?;
            let items = list(ctx, &[Some(&item), Some(&item), None])?;
            let item_copy = object(call(
                ctx,
                &p,
                "items",
                "(Ljava/util/Collection;)Ljava/util/List;",
                &[A::Reference(Some(&items))],
            )?)?;
            set_int(ctx, "SourceItem", &item, "value", 33)?;
            let zero = get(&vm, &item_copy, 0)?;
            let one = get(&vm, &item_copy, 1)?;
            let two = get(&vm, &item_copy, 2)?;
            println!(
                "items={}:{}:{}:{}:{}",
                !vm.same(Some(&item_copy), Some(&items))?,
                vm.same(zero.as_ref(), Some(&item))?,
                vm.same(one.as_ref(), Some(&item))?,
                int(ctx, "SourceItem", zero.as_ref().unwrap(), "value")?,
                two.is_none()
            );
            let unique = object(call(
                ctx,
                &p,
                "unique",
                "(Ljava/util/Collection;)Ljava/util/Set;",
                &[A::Reference(Some(&items))],
            )?)?;
            let unique_again = object(call(
                ctx,
                &p,
                "unique",
                "(Ljava/util/Collection;)Ljava/util/Set;",
                &[A::Reference(Some(&items))],
            )?)?;
            println!(
                "unique={}:{}:{}:{}",
                size(&vm, &unique)?,
                contains(&vm, &unique, Some(&item))?,
                contains(&vm, &unique, None)?,
                !vm.same(Some(&unique), Some(&unique_again))?
            );
            let integer = vm.load_class(&u("java.lang.Integer"), false)?;
            let wrong = object(
                vm.declared_method(&integer, &u("valueOf"), &u("(I)Ljava/lang/Integer;"))?
                    .invoke_static(&[A::Int(7)])?,
            )?;
            let any = list(ctx, &[Some(&wrong), Some(&text), None])?;
            let captured = object(call(
                ctx,
                &p,
                "capture",
                "(Ljava/util/List;)Ljava/util/List;",
                &[A::Reference(Some(&any))],
            )?)?;
            let c0 = get(&vm, &captured, 0)?;
            let c1 = get(&vm, &captured, 1)?;
            let c2 = get(&vm, &captured, 2)?;
            println!(
                "capture={}:{}:{}:{}",
                !vm.same(Some(&captured), Some(&any))?,
                vm.same(c0.as_ref(), Some(&wrong))?,
                vm.same(c1.as_ref(), Some(&text))?,
                c2.is_none()
            );
            let target = list(ctx, &[Some(&text)])?;
            let source = list(ctx, &[Some(&text), None])?;
            let appended = call(
                ctx,
                &p,
                "append",
                "(Ljava/util/List;Ljava/util/List;)I",
                &[A::Reference(Some(&target)), A::Reference(Some(&source))],
            )?
            .into_int()?;
            let a1 = get(&vm, &target, 1)?;
            let a2 = get(&vm, &target, 2)?;
            println!(
                "append={}:{}:{}",
                appended,
                vm.same(a1.as_ref(), Some(&text))?,
                a2.is_none()
            );
            let view = object(call(
                ctx,
                &p,
                "view",
                "(Ljava/util/List;)Ljava/util/Collection;",
                &[A::Reference(Some(&items))],
            )?)?;
            invoke(
                &vm,
                "java.util.List",
                &items,
                "add",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&item))],
            )?
            .into_boolean()?;
            println!(
                "view-live={}:{}",
                size(&vm, &view)?,
                contains(&vm, &view, Some(&item))?
            );
            error(
                &vm,
                invoke(&vm, "java.util.Collection", &view, "clear", "()V", &[]),
                "java.lang.UnsupportedOperationException",
            )?;
            println!("view-readonly=true");
            let sink = object(call(
                ctx,
                &p,
                "sink",
                "(Ljava/util/List;)LGenericSink;",
                &[A::Reference(Some(&source))],
            )?)?;
            let retained = vm
                .declared_method(
                    class(ctx, "GenericSink"),
                    &u("values"),
                    &u("()Ljava/util/Collection;"),
                )?
                .invoke_virtual(Some(&sink), &[])?
                .into_reference()?;
            let sink_first = call(
                ctx,
                &p,
                "sinkFirst",
                "(LGenericSink;)Ljava/lang/String;",
                &[A::Reference(Some(&sink))],
            )?
            .into_reference()?;
            println!(
                "sink={}:{}",
                vm.same(retained.as_ref(), Some(&source))?,
                vm.same(sink_first.as_ref(), Some(&text))?
            );
            let null_sink = object(call(
                ctx,
                &p,
                "sink",
                "(Ljava/util/List;)LGenericSink;",
                &[A::Reference(None)],
            )?)?;
            println!(
                "sink-null={}",
                vm.declared_method(
                    class(ctx, "GenericSink"),
                    &u("values"),
                    &u("()Ljava/util/Collection;")
                )?
                .invoke_virtual(Some(&null_sink), &[])?
                .into_reference()?
                .is_none()
            );
            let one = object(call(ctx, &p, "nested", "()Ljava/util/Map;", &[])?)?;
            let two = object(call(ctx, &p, "nested", "()Ljava/util/Map;", &[])?)?;
            println!(
                "nested={}:{}",
                invoke(&vm, "java.util.Map", &one, "isEmpty", "()Z", &[])?.into_boolean()?,
                !vm.same(Some(&one), Some(&two))?
            );
            let hash_map = vm.load_class(&u("java.util.HashMap"), false)?;
            let map = vm
                .declared_constructor(&hash_map, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let string = vm.load_class(&u("java.lang.String"), false)?;
            vm.declared_method(
                &hash_map,
                &u("put"),
                &u("(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;"),
            )?
            .invoke_virtual(
                Some(&map),
                &[
                    A::Reference(Some(string.as_reference())),
                    A::Reference(None),
                ],
            )?
            .into_reference()?;
            let forwarded = call(
                ctx,
                &p,
                "forward",
                "(Ljava/util/HashMap;)Ljava/util/Map;",
                &[A::Reference(Some(&map))],
            )?
            .into_reference()?;
            println!(
                "forward={}:{}",
                vm.same(forwarded.as_ref(), Some(&map))?,
                invoke(
                    &vm,
                    "java.util.Map",
                    &map,
                    "containsKey",
                    "(Ljava/lang/Object;)Z",
                    &[A::Reference(Some(string.as_reference()))]
                )?
                .into_boolean()?
            );
            let dirty = list(ctx, &[Some(&wrong)])?;
            let dirty_copy = object(call(
                ctx,
                &p,
                "strings",
                "(Ljava/util/Collection;)Ljava/util/List;",
                &[A::Reference(Some(&dirty))],
            )?)?;
            println!(
                "dirty-copy={}",
                vm.same(get(&vm, &dirty_copy, 0)?.as_ref(), Some(&wrong))?
            );
            error(
                &vm,
                call(
                    ctx,
                    &p,
                    "first",
                    "(Ljava/util/List;)Ljava/lang/String;",
                    &[A::Reference(Some(&dirty_copy))],
                ),
                "java.lang.ClassCastException",
            )?;
            println!("dirty-read=java.lang.ClassCastException");
            println!(
                "ordered={}:{}",
                call(
                    ctx,
                    &p,
                    "ordered",
                    "(Ljava/util/Collection;)I",
                    &[A::Reference(Some(&source))]
                )?
                .into_int()?,
                int(ctx, "GenericAdaptationProbe", &p, "marks")?
            );
            set_int(ctx, "GenericAdaptationProbe", &p, "marks", 0)?;
            error(
                &vm,
                call(
                    ctx,
                    &p,
                    "ordered",
                    "(Ljava/util/Collection;)I",
                    &[A::Reference(None)],
                ),
                "java.lang.NullPointerException",
            )?;
            println!(
                "ordered-null={}",
                int(ctx, "GenericAdaptationProbe", &p, "marks")?
            );
            let throwing = new(ctx, "ThrowingCollection")?;
            let ex = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&ex, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            vm.declared_field(
                class(ctx, "ThrowingCollection"),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?
            .set_reference(Some(&throwing), Some(&failure))?;
            let caught = error(
                &vm,
                call(
                    ctx,
                    &p,
                    "ordered",
                    "(Ljava/util/Collection;)I",
                    &[A::Reference(Some(&throwing))],
                ),
                "java.lang.IllegalStateException",
            )?;
            println!(
                "ordered-throw={}:{}:{}:{}",
                vm.same(Some(&caught), Some(&failure))?,
                int(ctx, "GenericAdaptationProbe", &p, "marks")?,
                int(ctx, "ThrowingCollection", &throwing, "sizeCalls")?,
                int(ctx, "ThrowingCollection", &throwing, "iteratorCalls")?
            );
            let changed_target = list(ctx, &[])?;
            let changed_source = list(ctx, &[Some(&text)])?;
            let pair_descriptor = "(Ljava/util/List;Ljava/util/List;)Z";
            println!(
                "changed={}",
                call(
                    ctx,
                    &p,
                    "changed",
                    pair_descriptor,
                    &[
                        A::Reference(Some(&changed_target)),
                        A::Reference(Some(&changed_source))
                    ]
                )?
                .into_boolean()?
            );
            let empty_source = list(ctx, &[])?;
            println!(
                "changed-empty={}",
                call(
                    ctx,
                    &p,
                    "changed",
                    pair_descriptor,
                    &[
                        A::Reference(Some(&changed_target)),
                        A::Reference(Some(&empty_source))
                    ]
                )?
                .into_boolean()?
            );
            let ordered_target = list(ctx, &[Some(&text)])?;
            let ordered_source = list(ctx, &[Some(&text)])?;
            set_int(ctx, "GenericAdaptationProbe", &p, "marks", 0)?;
            let discard_descriptor = "(Ljava/util/List;Ljava/util/List;)I";
            let marks = call(
                ctx,
                &p,
                "discardOrdered",
                discard_descriptor,
                &[
                    A::Reference(Some(&ordered_target)),
                    A::Reference(Some(&ordered_source)),
                ],
            )?
            .into_int()?;
            println!(
                "discard-ordered={}:{}:{}",
                marks,
                size(&vm, &ordered_target)?,
                vm.same(get(&vm, &ordered_target, 1)?.as_ref(), Some(&text))?
            );
            set_int(ctx, "GenericAdaptationProbe", &p, "marks", 0)?;
            error(
                &vm,
                call(
                    ctx,
                    &p,
                    "discardOrdered",
                    discard_descriptor,
                    &[A::Reference(None), A::Reference(Some(&ordered_source))],
                ),
                "java.lang.NullPointerException",
            )?;
            println!(
                "discard-null-receiver={}",
                int(ctx, "GenericAdaptationProbe", &p, "marks")?
            );
            set_int(ctx, "GenericAdaptationProbe", &p, "marks", 0)?;
            error(
                &vm,
                call(
                    ctx,
                    &p,
                    "discardOrdered",
                    discard_descriptor,
                    &[A::Reference(Some(&ordered_target)), A::Reference(None)],
                ),
                "java.lang.NullPointerException",
            )?;
            println!(
                "discard-null-source={}",
                int(ctx, "GenericAdaptationProbe", &p, "marks")?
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
