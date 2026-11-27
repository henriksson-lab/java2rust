include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, Jvm};
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn hex(units: &[u16]) -> String {
        use std::fmt::Write;
        let mut result = String::new();
        for unit in units {
            write!(result, "{unit:04x}").unwrap();
        }
        result
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>, name: &str) -> &'a JavaClass<'vm> {
        ctx._definitions.classes.get(name).unwrap().class()
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        values: &[Option<&JavaRef<'vm>>],
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let descriptor = format!(
            "({})Ljava/lang/String;",
            "Ljava/lang/String;".repeat(values.len())
        );
        let arguments = values
            .iter()
            .map(|value| A::Reference(*value))
            .collect::<Vec<_>>();
        Ok(ctx
            .vm
            .declared_method(
                class(ctx, "concatprobe.StringConcatProbe"),
                &u(name),
                &u(&descriptor),
            )?
            .invoke_virtual(Some(object), &arguments)?
            .into_reference()?
            .unwrap())
    }
    fn marks<'vm>(ctx: &JvmContext<'vm>, object: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(
                class(ctx, "concatprobe.StringConcatProbe"),
                &u("marks"),
                &u("I"),
            )?
            .get_int(Some(object))
    }
    fn set_int<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        value: i32,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(
                class(ctx, "concatprobe.StringConcatProbe"),
                &u(name),
                &u("I"),
            )?
            .set_int(Some(object), value)
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "concatprobe.StringConcatProbe",
            "concatprobe.ConcatMessage",
            "concatprobe.StringConcatOracle",
        ] {
            assert!(matches!(
                vm.load_class(&u(name), false),
                Err(Error::Java(_))
            ));
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let probe = vm
                .declared_constructor(class(ctx, "concatprobe.StringConcatProbe"), &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let a = vm.new_string(&u("a"))?;
            let b = vm.new_string(&u("b"))?;
            let c = vm.new_string(&u("c"))?;
            println!(
                "pair={}",
                hex(&vm.string_units(&call(ctx, &probe, "pair", &[Some(&a), Some(&b)])?)?)
            );
            println!(
                "null-left={}",
                hex(&vm.string_units(&call(ctx, &probe, "pair", &[None, Some(&b)])?)?)
            );
            println!(
                "null-both={}",
                hex(&vm.string_units(&call(ctx, &probe, "pair", &[None, None])?)?)
            );
            let left = vm.new_string(&[0, 0xd800])?;
            let right = vm.new_string(&[0xdfff, 90])?;
            println!(
                "utf16={}",
                hex(&vm.string_units(&call(ctx, &probe, "pair", &[Some(&left), Some(&right)])?)?)
            );
            println!(
                "nested={}",
                hex(&vm.string_units(&call(
                    ctx,
                    &probe,
                    "nested",
                    &[Some(&a), None, Some(&c)]
                )?)?)
            );
            let empty = vm.new_string(&[])?;
            let fresh = call(ctx, &probe, "dynamicEmpty", &[Some(&empty)])?;
            let literal = call(ctx, &probe, "emptyLiteral", &[])?;
            println!(
                "empty={}:{}:{}",
                hex(&vm.string_units(&fresh)?),
                !vm.same(Some(&fresh), Some(&empty))?,
                !vm.same(Some(&fresh), Some(&literal))?
            );
            let first = call(ctx, &probe, "pair", &[Some(&a), Some(&b)])?;
            let second = call(ctx, &probe, "pair", &[Some(&a), Some(&b)])?;
            let string = vm.load_class(&u("java.lang.String"), false)?;
            let equal = vm
                .declared_method(&string, &u("equals"), &u("(Ljava/lang/Object;)Z"))?
                .invoke_virtual(Some(&first), &[A::Reference(Some(&second))])?
                .into_boolean()?;
            let constant = call(ctx, &probe, "constant", &[])?;
            println!(
                "fresh={equal}:{}:{}",
                !vm.same(Some(&first), Some(&second))?,
                !vm.same(Some(&first), Some(&constant))?
            );
            let other_constant = call(ctx, &probe, "constant", &[])?;
            println!(
                "constant={}",
                vm.same(Some(&constant), Some(&other_constant))?
            );
            set_int(ctx, &probe, "marks", 0)?;
            let ordered = call(ctx, &probe, "ordered", &[None, Some(&b)])?;
            println!(
                "ordered={}:{}",
                hex(&vm.string_units(&ordered)?),
                marks(ctx, &probe)?
            );
            let error_class = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let failure = vm
                .declared_constructor(&error_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let field = vm.declared_field(
                class(ctx, "concatprobe.StringConcatProbe"),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?;
            field.set_reference(Some(&probe), Some(&failure))?;
            for stage in 1..=3 {
                set_int(ctx, &probe, "marks", 0)?;
                set_int(ctx, &probe, "failAt", stage)?;
                let error = match call(ctx, &probe, "ordered", &[Some(&a), Some(&b)]) {
                    Err(Error::Java(error)) => error,
                    other => panic!("expected retained Throwable: {other:?}"),
                };
                println!(
                    "throw-{stage}={}:{}",
                    vm.same(Some(&error), Some(&failure))?,
                    marks(ctx, &probe)?
                );
            }
            set_int(ctx, &probe, "marks", 0)?;
            set_int(ctx, &probe, "failAt", 2)?;
            field.set_reference(Some(&probe), None)?;
            let error = match call(ctx, &probe, "ordered", &[Some(&a), Some(&b)]) {
                Err(Error::Java(error)) => error,
                other => panic!("expected nullthrow: {other:?}"),
            };
            println!(
                "throw-null={}:{}",
                String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap(),
                marks(ctx, &probe)?
            );
            let prefix = vm.new_string(&u("prefix:"))?;
            let message = vm
                .declared_constructor(
                    class(ctx, "concatprobe.ConcatMessage"),
                    &u("(Ljava/lang/String;Ljava/lang/String;)V"),
                )?
                .begin_birth()?
                .finish(&[A::Reference(Some(&prefix)), A::Reference(None)])?;
            println!(
                "message={}",
                hex(&vm.string_units(&vm.throwable_message(&message)?.unwrap())?)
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
