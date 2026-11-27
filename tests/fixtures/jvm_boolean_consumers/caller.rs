include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get("booleanprobe.BooleanProbe")
            .unwrap()
            .class()
    }
    fn number<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        field: &str,
    ) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm
            .declared_field(class(ctx), &u(field), &u("I"))?
            .get_int(Some(object))
    }
    fn set_number<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        field: &str,
        value: i32,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx), &u(field), &u("I"))?
            .set_int(Some(object), value)
    }
    fn set_boolean_ref<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        field: &str,
        value: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, ()> {
        ctx.vm
            .declared_field(class(ctx), &u(field), &u("Ljava/lang/Boolean;"))?
            .set_reference(Some(object), value)
    }
    fn value<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        ctx.vm
            .declared_field(class(ctx), &u("value"), &u("Ljava/lang/Boolean;"))?
            .get_reference(Some(object))
    }
    fn reset<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        value: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, ()> {
        set_boolean_ref(ctx, object, "value", value)?;
        set_boolean_ref(ctx, object, "other", value)?;
        for field in ["effects", "receiverCalls", "clearAt"] {
            set_number(ctx, object, field, 0)?;
        }
        ctx.vm
            .declared_field(class(ctx), &u("effectValue"), &u("Z"))?
            .set_boolean(Some(object), true)?;
        ctx.vm
            .declared_field(
                class(ctx),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?
            .set_reference(Some(object), None)
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        gate: Option<bool>,
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        let desc = if gate.is_some() { "(Z)I" } else { "()I" };
        let args = gate.map(|gate| vec![A::Boolean(gate)]).unwrap_or_default();
        ctx.vm
            .declared_method(class(ctx), &u(name), &u(desc))?
            .invoke_virtual(Some(object), &args)
    }
    fn outcome<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
        name: &str,
        gate: Option<bool>,
    ) -> java2rust_jvm::Result<'vm, String> {
        match call(ctx, object, name, gate) {
            Ok(value) => Ok(value.into_int()?.to_string()),
            Err(Error::Java(error)) => {
                Ok(String::from_utf16(&ctx.vm.class_name(&ctx.vm.class_of(&error)?)?).unwrap())
            }
            Err(error) => Err(error),
        }
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "booleanprobe.BooleanProbe",
            "booleanprobe.BooleanConsumerOracle",
        ] {
            assert!(matches!(
                vm.load_class(&u(name), false),
                Err(Error::Java(_))
            ));
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let object = vm
                .declared_constructor(class(ctx), &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let boolean = vm.load_class(&u("java.lang.Boolean"), false)?;
            let false_ = vm
                .declared_field(&boolean, &u("FALSE"), &u("Ljava/lang/Boolean;"))?
                .get_static()?
                .into_reference()?
                .unwrap();
            let true_ = vm
                .declared_field(&boolean, &u("TRUE"), &u("Ljava/lang/Boolean;"))?
                .get_static()?
                .into_reference()?
                .unwrap();
            for (index, input) in [None, Some(&false_), Some(&true_)].into_iter().enumerate() {
                reset(ctx, &object, input)?;
                println!(
                    "basic-{index}={}:{}:{}:{}:{}",
                    outcome(ctx, &object, "off", None)?,
                    outcome(ctx, &object, "on", None)?,
                    outcome(ctx, &object, "direct", None)?,
                    outcome(ctx, &object, "negated", None)?,
                    vm.same(value(ctx, &object)?.as_ref(), input)?
                );
            }
            reset(ctx, &object, None)?;
            println!(
                "skip-null={}:{}:{}",
                outcome(ctx, &object, "lazyAnd", Some(false))?,
                outcome(ctx, &object, "lazyOr", Some(true))?,
                number(ctx, &object, "effects")?
            );
            reset(ctx, &object, Some(&false_))?;
            let a = outcome(ctx, &object, "lazyAnd", Some(true))?;
            let first = number(ctx, &object, "effects")?;
            let b = outcome(ctx, &object, "lazyOr", Some(false))?;
            println!(
                "lazy-false={a}:{first}:{b}:{}",
                number(ctx, &object, "effects")?
            );
            reset(ctx, &object, Some(&true_))?;
            let a = outcome(ctx, &object, "lazyOr", Some(false))?;
            let first = number(ctx, &object, "effects")?;
            let b = outcome(ctx, &object, "lazyAnd", Some(true))?;
            println!(
                "lazy-true={a}:{first}:{b}:{}",
                number(ctx, &object, "effects")?
            );
            reset(ctx, &object, Some(&true_))?;
            let error_class = vm.load_class(&u("java.lang.IllegalStateException"), false)?;
            let failure = vm
                .declared_constructor(&error_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            vm.declared_field(
                class(ctx),
                &u("failure"),
                &u("Ljava/lang/RuntimeException;"),
            )?
            .set_reference(Some(&object), Some(&failure))?;
            let error = match call(ctx, &object, "lazyAnd", Some(true)) {
                Err(Error::Java(error)) => error,
                other => panic!("expected retained failure: {other:?}"),
            };
            println!(
                "effect-throw={}:{}",
                vm.same(Some(&error), Some(&failure))?,
                number(ctx, &object, "effects")?
            );
            reset(ctx, &object, Some(&true_))?;
            set_number(ctx, &object, "clearAt", 2)?;
            println!(
                "two-reads={}:{}:{}",
                outcome(ctx, &object, "independentReads", None)?,
                number(ctx, &object, "receiverCalls")?,
                value(ctx, &object)?.is_none()
            );
            reset(ctx, &object, None)?;
            println!(
                "one-read={}:{}",
                outcome(ctx, &object, "independentReads", None)?,
                number(ctx, &object, "receiverCalls")?
            );
            reset(ctx, &object, Some(&true_))?;
            let skipped = outcome(ctx, &object, "lazyNullReceiver", Some(false))?;
            let before = number(ctx, &object, "receiverCalls")?;
            let required = outcome(ctx, &object, "lazyNullReceiver", Some(true))?;
            println!(
                "null-receiver={skipped}:{before}:{required}:{}",
                number(ctx, &object, "receiverCalls")?
            );
            reset(ctx, &object, None)?;
            println!(
                "refs-null={}:{}",
                call(ctx, &object, "referenceIdentity", None)?.into_int()?,
                call(ctx, &object, "nullableReference", None)?.into_int()?
            );
            reset(ctx, &object, Some(&true_))?;
            set_boolean_ref(ctx, &object, "other", Some(&false_))?;
            println!(
                "refs-distinct={}:{}",
                call(ctx, &object, "referenceIdentity", None)?.into_int()?,
                call(ctx, &object, "nullableReference", None)?.into_int()?
            );
            for (tag, input) in [
                ("false", Some(&false_)),
                ("true", Some(&true_)),
                ("null", None),
            ] {
                reset(ctx, &object, input)?;
                println!("loop-{tag}={}", outcome(ctx, &object, "loop", None)?);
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
