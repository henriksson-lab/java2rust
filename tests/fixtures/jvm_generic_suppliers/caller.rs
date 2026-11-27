include!("component.rs");
mod probe_local {
    use super::{JvmContext, with_selected_jvm_callbacks};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaValue, Jvm};
    fn u(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>) -> &'a JavaClass<'vm> {
        ctx._definitions.classes.get("genericprobe.GenericProbe").unwrap().class()
    }
    fn call<'vm>(ctx: &JvmContext<'vm>, name: &str, desc: &str, args: &[A<'_>]) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm.declared_method(class(ctx), &u(name), &u(desc))?.invoke_static(args)
    }
    fn count<'vm>(ctx: &JvmContext<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        ctx.vm.declared_field(class(ctx), &u("calls"), &u("I"))?.get_static()?.into_int()
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for binary in ["genericprobe.GenericProbe", "genericprobe.GenericSupplierOracle"] {
            assert!(matches!(vm.load_class(&u(binary), false), Err(Error::Java(_))));
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let empty = call(ctx, "empty", "()Ljava/util/function/Supplier;", &[])?.into_reference()?;
            println!("emptyCreated={}:{}", empty.is_some(), count(ctx)?);
            let absent = call(ctx, "absent", "()Ljava/lang/Object;", &[])?.into_reference()?;
            println!("absent={}:{}", absent.is_none(), count(ctx)?);
            let bounded = call(ctx, "boundedAbsent", "()Ljava/lang/String;", &[])?.into_reference()?;
            println!("bounded={}", bounded.is_none());
            let value = call(ctx, "value", "()Ljava/lang/String;", &[])?.into_reference()?.unwrap();
            println!("value={}", String::from_utf16(&vm.string_units(&value)?).unwrap());
            let missing = call(ctx, "choose", "(Ljava/util/function/Supplier;)Ljava/lang/Object;", &[A::Reference(None)])?.into_reference()?;
            println!("nullSupplier={}", missing.is_none());
            for label in ["countedFirst", "countedSecond"] {
                let missing = call(ctx, "countedAbsent", "()Ljava/lang/Object;", &[])?.into_reference()?;
                println!("{}={}:{}", label, missing.is_none(), count(ctx)?);
            }
            Ok(())
        }).unwrap();
        vm.close().unwrap();
    }
}
fn main() { probe_local::run() }
