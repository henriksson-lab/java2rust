include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, Jvm, Method};
    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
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
        ctx._definitions
            .classes
            .get(name)
            .expect("owned Source definition")
            .class()
    }
    fn observe<'vm>(
        vm: &'vm Jvm,
        accept: &Method<'vm>,
        handler: &JavaRef<'vm>,
        value: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, String> {
        let system = vm.load_class(&u("java.lang.System"), false)?;
        let saved = vm
            .declared_field(&system, &u("out"), &u("Ljava/io/PrintStream;"))?
            .get_static()?
            .into_reference()?
            .unwrap();
        let baos = vm.load_class(&u("java.io.ByteArrayOutputStream"), false)?;
        let bytes = vm
            .declared_constructor(&baos, &u("()V"))?
            .begin_birth()?
            .finish(&[])?;
        let print = vm.load_class(&u("java.io.PrintStream"), false)?;
        let utf8 = vm.new_string(&u("UTF-8"))?;
        let replacement = vm
            .declared_constructor(&print, &u("(Ljava/io/OutputStream;ZLjava/lang/String;)V"))?
            .begin_birth()?
            .finish(&[
                A::Reference(Some(&bytes)),
                A::Boolean(true),
                A::Reference(Some(&utf8)),
            ])?;
        let set_out = vm.declared_method(&system, &u("setOut"), &u("(Ljava/io/PrintStream;)V"))?;
        set_out
            .invoke_static(&[A::Reference(Some(&replacement))])?
            .into_void()?;
        let invocation = accept.invoke_interface(Some(handler), &[A::Reference(value)]);
        // Restore Java state before propagating any observer or invocation error.
        let flushed = vm
            .declared_method(&print, &u("flush"), &u("()V"))
            .and_then(|method| method.invoke_virtual(Some(&replacement), &[]));
        set_out
            .invoke_static(&[A::Reference(Some(&saved))])?
            .into_void()?;
        flushed?.into_void()?;
        let outcome = match invocation {
            Ok(value) => {
                value.into_void()?;
                "ok".into()
            }
            Err(Error::Java(error)) => {
                String::from_utf16(&vm.class_name(&vm.class_of(&error)?)?).unwrap()
            }
            Err(error) => return Err(error),
        };
        let text = vm
            .declared_method(
                &baos,
                &u("toString"),
                &u("(Ljava/lang/String;)Ljava/lang/String;"),
            )?
            .invoke_virtual(Some(&bytes), &[A::Reference(Some(&utf8))])?
            .into_reference()?
            .unwrap();
        Ok(format!("{outcome}:{}", hex(&vm.string_units(&text)?)))
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for name in [
            "org.apache.commons.cli.Option",
            "org.apache.commons.cli.CommandLine$Builder",
            "org.apache.commons.cli.DeprecatedHandlerOracle",
        ] {
            assert!(
                matches!(vm.load_class(&u(name), false), Err(Error::Java(_))),
                "no original Source algorithms on runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let handler_field = vm.declared_field(class(ctx, "org.apache.commons.cli.CommandLine$Builder"), &u("DEPRECATED_HANDLER"), &u("Ljava/util/function/Consumer;"))?;
            let handler = handler_field.get_static()?.into_reference()?.unwrap();
            let repeated = handler_field.get_static()?.into_reference()?.unwrap();
            println!("handler={}", vm.same(Some(&handler), Some(&repeated))?);
            let consumer = vm.load_class(&u("java.util.function.Consumer"), false)?;
            let accept = vm.declared_method(&consumer, &u("accept"), &u("(Ljava/lang/Object;)V"))?.prepare_public_interface()?;
            let opt = vm.new_string(&u("p"))?;
            let option = class(ctx, "org.apache.commons.cli.Option");
            let builder = vm.declared_method(option, &u("builder"), &u("(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;"))?.invoke_static(&[A::Reference(Some(&opt))])?.into_reference()?.unwrap();
            let builder_class = class(ctx, "org.apache.commons.cli.Option$Builder");
            let build = vm.declared_method(builder_class, &u("build"), &u("()Lorg/apache/commons/cli/Option;"))?;
            let plain = build.invoke_virtual(Some(&builder), &[])?.into_reference()?.unwrap();
            println!("plain={}", observe(&vm, &accept, &handler, Some(&plain))?);
            vm.declared_method(builder_class, &u("deprecated"), &u("()Lorg/apache/commons/cli/Option$Builder;"))?.invoke_virtual(Some(&builder), &[])?.into_reference()?;
            let deprecated = build.invoke_virtual(Some(&builder), &[])?.into_reference()?.unwrap();
            println!("deprecated={}", observe(&vm, &accept, &handler, Some(&deprecated))?);
            vm.declared_method(builder_class, &u("deprecated"), &u("(Lorg/apache/commons/cli/DeprecatedAttributes;)Lorg/apache/commons/cli/Option$Builder;"))?.invoke_virtual(Some(&builder), &[A::Reference(None)])?.into_reference()?;
            let reset = build.invoke_virtual(Some(&builder), &[])?.into_reference()?.unwrap();
            println!("reset={}", observe(&vm, &accept, &handler, Some(&reset))?);
            println!("snapshot={}", observe(&vm, &accept, &handler, Some(&deprecated))?);
            println!("null={}", observe(&vm, &accept, &handler, None)?);
            let wrong = vm.new_string(&u("wrong"))?;
            println!("wrong={}", observe(&vm, &accept, &handler, Some(&wrong))?);
            Ok(())
        }).unwrap();
        vm.close().unwrap();
    }
}
fn main() {
    probe_local::run();
}
