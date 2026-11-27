include!("component.rs");
mod probe_local {
    use super::with_selected_jvm_callbacks;
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm, Method};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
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
        Ok(value.into_reference()?.expect("nonnull observed literal"))
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in ["ClassLiteralProbe", "ClassLiteralOracle", "LiteralTarget"] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "original classes absent from runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |context| {
            let class = context
                ._definitions
                .classes
                .get("ClassLiteralProbe")
                .unwrap()
                .class();
            let target = context
                ._definitions
                .classes
                .get("LiteralTarget")
                .unwrap()
                .class();
            let shadow = context
                ._definitions
                .classes
                .get("ClassLiteralProbe$String")
                .unwrap()
                .class();
            let counter = context
                ._definitions
                .classes
                .get("LiteralCounter")
                .unwrap()
                .class();
            let marks = vm.declared_field(counter, &u("marks"), &u("I"))?;
            println!("before={}", marks.get_static()?.into_int()?);
            let probe = vm
                .declared_constructor(class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let date = vm.load_class(&u("java.util.Date"), false)?;
            let sql = vm.load_class(&u("java.sql.Date"), false)?;
            let url = vm.load_class(&u("java.net.URL"), false)?;
            let files = vm.load_class(&u("[Ljava.io.File;"), false)?;
            let file = vm.load_class(&u("java.io.File"), false)?;
            let string = vm.load_class(&u("java.lang.String"), false)?;
            let date_field = object(
                vm.declared_field(class, &u("DATE_VALUE"), &u("Ljava/lang/Class;"))?
                    .get_static()?,
            )?;
            let url_field = object(
                vm.declared_field(class, &u("URL_VALUE"), &u("Ljava/lang/Class;"))?
                    .get_static()?,
            )?;
            let files_field = object(
                vm.declared_field(class, &u("FILES_VALUE"), &u("Ljava/lang/Class;"))?
                    .get_static()?,
            )?;
            println!(
                "fields={}:{}:{}",
                vm.same(Some(&date_field), Some(date.as_reference()))?,
                vm.same(Some(&url_field), Some(url.as_reference()))?,
                vm.same(Some(&files_field), Some(files.as_reference()))?
            );
            let dates = method(&vm, class, "dates", "(Z)Ljava/lang/Class;")?;
            let yes = object(dates.invoke_virtual(Some(&probe), &[A::Boolean(true)])?)?;
            let no = object(dates.invoke_virtual(Some(&probe), &[A::Boolean(false)])?)?;
            let repeated = method(&vm, class, "repeatedDate", "()Z")?
                .invoke_virtual(Some(&probe), &[])?
                .into_boolean()?;
            println!(
                "sites={}:{}:{}",
                vm.same(Some(&yes), Some(date.as_reference()))?,
                vm.same(Some(&no), Some(sql.as_reference()))?,
                repeated
            );
            let argument = object(
                method(&vm, class, "argument", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&probe), &[])?,
            )?;
            let saved = method(&vm, class, "saved", "()Ljava/lang/Class;")?;
            let stored = object(saved.invoke_virtual(Some(&probe), &[])?)?;
            println!(
                "argument={}:{}",
                vm.same(Some(&argument), Some(date.as_reference()))?,
                vm.same(Some(&argument), Some(&stored))?
            );
            method(&vm, class, "store", "()V")?
                .invoke_virtual(Some(&probe), &[])?
                .into_void()?;
            let stored = object(saved.invoke_virtual(Some(&probe), &[])?)?;
            println!(
                "store={}",
                vm.same(Some(&stored), Some(string.as_reference()))?
            );
            let actual_files = object(
                method(&vm, class, "files", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&probe), &[])?,
            )?;
            let class_class = vm.load_class(&u("java.lang.Class"), false)?;
            let component = object(
                method(&vm, &class_class, "getComponentType", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&actual_files), &[])?,
            )?;
            println!(
                "array={}:{}",
                vm.same(Some(&actual_files), Some(files.as_reference()))?,
                vm.same(Some(&component), Some(file.as_reference()))?
            );
            let source = object(
                method(&vm, class, "source", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&probe), &[])?,
            )?;
            println!(
                "source={}",
                vm.same(Some(&source), Some(target.as_reference()))?
            );
            let actual_shadow = object(
                method(&vm, class, "sourceString", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&probe), &[])?,
            )?;
            let actual_jdk = object(
                method(&vm, class, "jdkString", "()Ljava/lang/Class;")?
                    .invoke_virtual(Some(&probe), &[])?,
            )?;
            println!(
                "shadow={}:{}:{}",
                vm.same(Some(&actual_shadow), Some(shadow.as_reference()))?,
                vm.same(Some(&actual_jdk), Some(string.as_reference()))?,
                !vm.same(Some(&actual_shadow), Some(&actual_jdk))?
            );
            println!("literal-init={}", marks.get_static()?.into_int()?);
            let ping = method(&vm, target, "ping", "()I")?
                .invoke_static(&[])?
                .into_int()?;
            println!("active-init={}:{}", ping, marks.get_static()?.into_int()?);
            Ok(())
        })
        .unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run()
}
