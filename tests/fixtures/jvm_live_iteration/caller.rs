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
            .expect("owned fixture definition")
            .class()
    }
    fn new<'vm>(ctx: &JvmContext<'vm>, name: &str) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        ctx.vm
            .declared_constructor(class(ctx, name), &u("()V"))?
            .begin_birth()?
            .finish(&[])
    }
    fn object<'vm>(value: JavaValue<'vm>) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(value
            .into_reference()?
            .expect("nonnull observer setup value"))
    }
    fn set_ref<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        receiver: &JavaRef<'vm>,
        name: &str,
        descriptor: &str,
        value: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(name), &u(descriptor))?
            .set_reference(Some(receiver), value)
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
    fn set_int<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        receiver: &JavaRef<'vm>,
        name: &str,
        value: i32,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(name), &u("I"))?
            .set_int(Some(receiver), value)
    }
    fn flag<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        receiver: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx, owner), &u(name), &u("Z"))?
            .set_boolean(Some(receiver), true)
    }
    fn invoke<'vm>(
        ctx: &JvmContext<'vm>,
        receiver: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm
            .declared_method(class(ctx, "LiveIterationProbe"), &u(name), &u("()I"))?
            .invoke_virtual(Some(receiver), &[])
    }
    fn error<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, JavaValue<'vm>>,
        expected: &str,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        match result {
            Err(Error::Java(value)) => {
                assert_eq!(vm.class_name(&vm.class_of(&value)?)?, u(expected));
                Ok(value)
            }
            Err(other) => Err(other),
            Ok(_) => panic!("expected original Java failure"),
        }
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
        for value in values {
            add.invoke_virtual(Some(&list), &[A::Reference(*value)])?
                .into_boolean()?;
        }
        Ok(list)
    }
    fn cursor<'vm>(
        ctx: &JvmContext<'vm>,
        values: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let c = new(ctx, "LiveCursor")?;
        set_ref(
            ctx,
            "LiveCursor",
            &c,
            "values",
            "Ljava/util/List;",
            Some(values),
        )?;
        Ok(c)
    }
    fn iterable<'vm>(
        ctx: &JvmContext<'vm>,
        cursor: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let i = new(ctx, "LiveIterable")?;
        set_ref(
            ctx,
            "LiveIterable",
            &i,
            "cursor",
            "Ljava/util/Iterator;",
            cursor,
        )?;
        Ok(i)
    }
    fn fresh<'vm>(
        ctx: &JvmContext<'vm>,
        values: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let i = iterable(ctx, None)?;
        set_ref(
            ctx,
            "LiveIterable",
            &i,
            "values",
            "Ljava/util/List;",
            Some(values),
        )?;
        flag(ctx, "LiveIterable", &i, "fresh")?;
        Ok(i)
    }
    fn probe<'vm>(
        ctx: &JvmContext<'vm>,
        strings: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let p = new(ctx, "LiveIterationProbe")?;
        set_ref(
            ctx,
            "LiveIterationProbe",
            &p,
            "strings",
            "Ljava/lang/Iterable;",
            strings,
        )?;
        Ok(p)
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in ["LiveIterationProbe", "LiveIterationOracle", "LiveCursor"] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original algorithms absent from runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let a = vm.new_string(&u("a"))?;
            let bc = vm.new_string(&u("bc"))?;
            let b = vm.new_string(&u("b"))?;
            let values = list(ctx, &[Some(&a), Some(&bc)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            println!(
                "strings={}:{}:{}:{}:{}:{}",
                invoke(ctx, &p, "scanStrings")?.into_int()?,
                int(ctx, "LiveIterationProbe", &p, "iterableCalls")?,
                int(ctx, "LiveIterable", &i, "calls")?,
                int(ctx, "LiveCursor", &c, "hasNextCalls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let values = list(ctx, &[Some(&a), Some(&bc)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            println!(
                "generic={}:{}:{}:{}",
                invoke(ctx, &p, "genericStrings")?.into_int()?,
                int(ctx, "LiveIterable", &i, "calls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let values = list(ctx, &[])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            println!(
                "empty={}:{}:{}",
                invoke(ctx, &p, "scanStrings")?.into_int()?,
                int(ctx, "LiveCursor", &c, "hasNextCalls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?
            );
            let p = probe(ctx, None)?;
            error(
                &vm,
                invoke(ctx, &p, "scanStrings"),
                "java.lang.NullPointerException",
            )?;
            println!(
                "null-iterable={}:{}",
                int(ctx, "LiveIterationProbe", &p, "iterableCalls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let i = iterable(ctx, None)?;
            let p = probe(ctx, Some(&i))?;
            error(
                &vm,
                invoke(ctx, &p, "scanStrings"),
                "java.lang.NullPointerException",
            )?;
            println!(
                "null-iterator={}:{}:{}",
                int(ctx, "LiveIterationProbe", &p, "iterableCalls")?,
                int(ctx, "LiveIterable", &i, "calls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let values = list(ctx, &[None, Some(&a)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            println!(
                "null-element={}:{}:{}:{}",
                invoke(ctx, &p, "scanStrings")?.into_int()?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterationProbe", &p, "nulls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?
            );
            let integer = vm.load_class(&u("java.lang.Integer"), false)?;
            let wrong = object(
                vm.declared_method(&integer, &u("valueOf"), &u("(I)Ljava/lang/Integer;"))?
                    .invoke_static(&[A::Int(1)])?,
            )?;
            let values = list(ctx, &[Some(&a), Some(&wrong)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            error(
                &vm,
                invoke(ctx, &p, "scanStrings"),
                "java.lang.ClassCastException",
            )?;
            println!(
                "wrong-element={}:{}:{}:{}",
                int(ctx, "LiveCursor", &c, "nextCalls")?,
                int(ctx, "LiveCursor", &c, "position")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterationProbe", &p, "sum")?
            );
            let exception = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let message = vm.new_string(&u("retained"))?;
            let failure = vm
                .declared_constructor(&exception, &u("(Ljava/lang/String;)V"))?
                .begin_birth()?
                .finish(&[A::Reference(Some(&message))])?;
            for (flag_name, label) in [
                ("failHasNext", "has-next-throw"),
                ("failNext", "next-throw"),
            ] {
                let values = list(ctx, &[Some(&a)])?;
                let c = cursor(ctx, &values)?;
                set_ref(
                    ctx,
                    "LiveCursor",
                    &c,
                    "failure",
                    "Ljava/lang/RuntimeException;",
                    Some(&failure),
                )?;
                flag(ctx, "LiveCursor", &c, flag_name)?;
                let i = iterable(ctx, Some(&c))?;
                let p = probe(ctx, Some(&i))?;
                let caught = error(
                    &vm,
                    invoke(ctx, &p, "scanStrings"),
                    "java.lang.IllegalStateException",
                )?;
                if flag_name == "failHasNext" {
                    println!(
                        "{label}={}:{}:{}:{}",
                        vm.same(Some(&caught), Some(&failure))?,
                        int(ctx, "LiveCursor", &c, "hasNextCalls")?,
                        int(ctx, "LiveCursor", &c, "nextCalls")?,
                        int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
                    );
                } else {
                    println!(
                        "{label}={}:{}:{}:{}:{}",
                        vm.same(Some(&caught), Some(&failure))?,
                        int(ctx, "LiveCursor", &c, "hasNextCalls")?,
                        int(ctx, "LiveCursor", &c, "nextCalls")?,
                        int(ctx, "LiveCursor", &c, "position")?,
                        int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
                    );
                }
            }
            let long = vm.new_string(&u("long"))?;
            let values = list(ctx, &[Some(&a), Some(&b)])?;
            let i = fresh(ctx, &values)?;
            let p = probe(ctx, Some(&i))?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "live",
                "Ljava/util/List;",
                Some(&values),
            )?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "replacement",
                "Ljava/lang/Object;",
                Some(&long),
            )?;
            set_int(ctx, "LiveIterationProbe", &p, "mutation", 1)?;
            let value = invoke(ctx, &p, "scanStrings")?.into_int()?;
            let array_list = vm.load_class(&u("java.util.ArrayList"), false)?;
            let replaced = vm
                .declared_method(&array_list, &u("get"), &u("(I)Ljava/lang/Object;"))?
                .invoke_virtual(Some(&values), &[A::Int(1)])?
                .into_reference()?;
            println!(
                "live-set={}:{}:{}:{}",
                value,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterable", &i, "calls")?,
                vm.same(replaced.as_ref(), Some(&long))?
            );
            let tail = vm.new_string(&u("tail"))?;
            let values = list(ctx, &[Some(&a), Some(&b)])?;
            let i = fresh(ctx, &values)?;
            let p = probe(ctx, Some(&i))?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "live",
                "Ljava/util/List;",
                Some(&values),
            )?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "replacement",
                "Ljava/lang/Object;",
                Some(&tail),
            )?;
            set_int(ctx, "LiveIterationProbe", &p, "mutation", 2)?;
            error(
                &vm,
                invoke(ctx, &p, "scanStrings"),
                "java.util.ConcurrentModificationException",
            )?;
            let size = vm
                .declared_method(&array_list, &u("size"), &u("()I"))?
                .invoke_virtual(Some(&values), &[])?
                .into_int()?;
            println!(
                "fail-fast={}:{}:{}",
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterationProbe", &p, "sum")?,
                size
            );
            let values = list(ctx, &[Some(&a), Some(&bc)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, Some(&i))?;
            println!(
                "break={}:{}:{}:{}",
                invoke(ctx, &p, "breakAfterOne")?.into_int()?,
                int(ctx, "LiveCursor", &c, "hasNextCalls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let n = new(ctx, "LiveNode")?;
            set_int(ctx, "LiveNode", &n, "value", 7)?;
            let values = list(ctx, &[Some(&n), Some(&n), None])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, None)?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "nodes",
                "Ljava/lang/Iterable;",
                Some(&i),
            )?;
            println!(
                "nodes={}:{}:{}:{}:{}",
                invoke(ctx, &p, "scanNodes")?.into_int()?,
                int(ctx, "LiveNode", &n, "value")?,
                int(ctx, "LiveIterationProbe", &p, "nulls")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?
            );
            let text = vm.new_string(&u("text"))?;
            let values = list(ctx, &[Some(&text)])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, None)?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "nodes",
                "Ljava/lang/Iterable;",
                Some(&i),
            )?;
            error(
                &vm,
                invoke(ctx, &p, "scanNodes"),
                "java.lang.ClassCastException",
            )?;
            println!(
                "wrong-node={}:{}:{}",
                int(ctx, "LiveCursor", &c, "nextCalls")?,
                int(ctx, "LiveCursor", &c, "position")?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?
            );
            let values = list(ctx, &[Some(&text), Some(&n), None])?;
            let c = cursor(ctx, &values)?;
            let i = iterable(ctx, Some(&c))?;
            let p = probe(ctx, None)?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "objects",
                "Ljava/lang/Iterable;",
                Some(&i),
            )?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "replacement",
                "Ljava/lang/Object;",
                Some(&n),
            )?;
            println!(
                "objects={}:{}:{}:{}",
                invoke(ctx, &p, "scanObjects")?.into_int()?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterationProbe", &p, "nulls")?,
                int(ctx, "LiveCursor", &c, "nextCalls")?
            );
            let bb = vm.new_string(&u("bb"))?;
            let ccc = vm.new_string(&u("ccc"))?;
            let outer_values = list(ctx, &[Some(&a), Some(&bb), Some(&ccc)])?;
            let outer = fresh(ctx, &outer_values)?;
            let object_class = vm.load_class(&u("java.lang.Object"), false)?;
            let mark = vm
                .declared_constructor(&object_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let inner_values = list(ctx, &[Some(&mark), None])?;
            let inner = fresh(ctx, &inner_values)?;
            let p = probe(ctx, Some(&outer))?;
            set_ref(
                ctx,
                "LiveIterationProbe",
                &p,
                "objects",
                "Ljava/lang/Iterable;",
                Some(&inner),
            )?;
            println!(
                "labels={}:{}:{}:{}",
                invoke(ctx, &p, "labels")?.into_int()?,
                int(ctx, "LiveIterationProbe", &p, "bodyCalls")?,
                int(ctx, "LiveIterationProbe", &p, "innerCalls")?,
                int(ctx, "LiveIterable", &inner, "calls")?
            );
            let string_class = vm.load_class(&u("java.lang.String"), false)?;
            let input = vm.new_object_array(&string_class, 2, None)?;
            vm.object_array_set(Some(&input), 0, Some(&a))?;
            vm.object_array_set(Some(&input), 1, Some(&bc))?;
            let array = vm
                .declared_method(
                    class(ctx, "LiveIterationProbe"),
                    &u("scanArray"),
                    &u("([Ljava/lang/String;)I"),
                )?
                .invoke_virtual(Some(&p), &[A::Reference(Some(&input))])?
                .into_int()?;
            println!("array={array}");
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run();
}
