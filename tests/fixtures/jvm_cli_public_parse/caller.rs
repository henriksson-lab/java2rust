include!("component.rs");
mod probe_local {
    use super::{with_selected_jvm_callbacks, JvmContext};
    use java2rust_jvm::{Error, JavaArgument as A, JavaClass, JavaRef, JavaValue, Jvm};
    const OPTIONS: &str = "org.apache.commons.cli.Options";
    const PARSER: &str = "org.apache.commons.cli.DefaultParser";
    const LINE: &str = "org.apache.commons.cli.CommandLine";
    const OPTION: &str = "org.apache.commons.cli.Option";
    fn u(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }
    fn class<'a, 'vm>(ctx: &'a JvmContext<'vm>, name: &str) -> &'a JavaClass<'vm> {
        ctx._definitions
            .classes
            .get(name)
            .expect("actual owned Source class")
            .class()
    }
    fn call<'vm>(
        ctx: &JvmContext<'vm>,
        owner: &str,
        object: &JavaRef<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        ctx.vm
            .declared_method(class(ctx, owner), &u(name), &u(desc))?
            .invoke_virtual(Some(object), args)
    }
    fn hex<'vm>(vm: &'vm Jvm, value: Option<&JavaRef<'vm>>) -> java2rust_jvm::Result<'vm, String> {
        use std::fmt::Write;
        let Some(value) = value else {
            return Ok("-".into());
        };
        let mut result = String::new();
        for unit in vm.string_units(value)? {
            write!(result, "{unit:04x}").unwrap();
        }
        Ok(result)
    }
    fn values<'vm>(
        vm: &'vm Jvm,
        array: Option<&JavaRef<'vm>>,
    ) -> java2rust_jvm::Result<'vm, String> {
        let Some(array) = array else {
            return Ok("-".into());
        };
        let mut result = Vec::new();
        for index in 0..vm.array_length(Some(array))? {
            result.push(hex(vm, vm.object_array_get(Some(array), index)?.as_ref())?);
        }
        Ok(format!("[{}]", result.join(", ")))
    }
    fn words<'vm>(vm: &'vm Jvm, words: &[&str]) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let string = vm.load_class(&u("java.lang.String"), false)?;
        let array = vm.new_object_array(&string, words.len() as i32, None)?;
        for (index, word) in words.iter().enumerate() {
            let text = vm.new_string(&u(word))?;
            vm.object_array_set(Some(&array), index as i32, Some(&text))?;
        }
        Ok(array)
    }
    fn options<'vm>(ctx: &JvmContext<'vm>) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let vm = ctx.vm;
        let object = vm
            .declared_constructor(class(ctx, OPTIONS), &u("()V"))?
            .begin_birth()?
            .finish(&[])?;
        for (name, long, arg, description, required) in [
            ("o", "output", true, "out", false),
            ("v", "verbose", false, "verbose", false),
            ("n", "number", true, "number", false),
            ("r", "required", true, "required", true),
        ] {
            let name = vm.new_string(&u(name))?;
            let long = vm.new_string(&u(long))?;
            let description = vm.new_string(&u(description))?;
            call(ctx,OPTIONS,&object,if required{"addRequiredOption"}else{"addOption"},"(Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)Lorg/apache/commons/cli/Options;",&[A::Reference(Some(&name)),A::Reference(Some(&long)),A::Boolean(arg),A::Reference(Some(&description))])?.into_reference()?;
        }
        Ok(object)
    }
    enum ParseMode<'a, 'vm> {
        Plain,
        Stop(bool),
        Properties(&'a JavaRef<'vm>),
    }
    fn parse<'vm>(
        ctx: &JvmContext<'vm>,
        parser: &JavaRef<'vm>,
        options: &JavaRef<'vm>,
        args: Option<&JavaRef<'vm>>,
        mode: ParseMode<'_, 'vm>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let mut arguments = vec![A::Reference(Some(options)), A::Reference(args)];
        let desc=match mode{
            ParseMode::Plain=>"(Lorg/apache/commons/cli/Options;[Ljava/lang/String;)Lorg/apache/commons/cli/CommandLine;",
            ParseMode::Stop(stop)=>{arguments.push(A::Boolean(stop));"(Lorg/apache/commons/cli/Options;[Ljava/lang/String;Z)Lorg/apache/commons/cli/CommandLine;"},
            ParseMode::Properties(properties)=>{arguments.push(A::Reference(Some(properties)));"(Lorg/apache/commons/cli/Options;[Ljava/lang/String;Ljava/util/Properties;)Lorg/apache/commons/cli/CommandLine;"},
        };
        Ok(call(ctx, PARSER, parser, "parse", desc, &arguments)?
            .into_reference()?
            .unwrap())
    }
    fn option<'vm>(
        ctx: &JvmContext<'vm>,
        options: &JavaRef<'vm>,
        key: &str,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let text = ctx.vm.new_string(&u(key))?;
        Ok(call(
            ctx,
            OPTIONS,
            options,
            "getOption",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option;",
            &[A::Reference(Some(&text))],
        )?
        .into_reference()?
        .unwrap())
    }
    fn query<'vm>(
        ctx: &JvmContext<'vm>,
        line: &JavaRef<'vm>,
        key: &str,
    ) -> java2rust_jvm::Result<'vm, Option<JavaRef<'vm>>> {
        let text = ctx.vm.new_string(&u(key))?;
        call(
            ctx,
            LINE,
            line,
            "getOptionValue",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[A::Reference(Some(&text))],
        )?
        .into_reference()
    }
    fn has<'vm>(
        ctx: &JvmContext<'vm>,
        line: &JavaRef<'vm>,
        key: &str,
    ) -> java2rust_jvm::Result<'vm, bool> {
        let text = ctx.vm.new_string(&u(key))?;
        call(
            ctx,
            LINE,
            line,
            "hasOption",
            "(Ljava/lang/String;)Z",
            &[A::Reference(Some(&text))],
        )?
        .into_boolean()
    }
    fn args<'vm>(
        ctx: &JvmContext<'vm>,
        line: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(
            call(ctx, LINE, line, "getArgs", "()[Ljava/lang/String;", &[])?
                .into_reference()?
                .unwrap(),
        )
    }
    fn list<'vm>(
        ctx: &JvmContext<'vm>,
        object: &JavaRef<'vm>,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        Ok(call(
            ctx,
            OPTION,
            object,
            "getValuesList",
            "()Ljava/util/List;",
            &[],
        )?
        .into_reference()?
        .unwrap())
    }
    fn interface<'vm>(
        vm: &'vm Jvm,
        object: &JavaRef<'vm>,
        name: &str,
        desc: &str,
        args: &[A<'_>],
    ) -> java2rust_jvm::Result<'vm, JavaValue<'vm>> {
        let owner = vm.load_class(&u("java.util.List"), false)?;
        vm.declared_method(&owner, &u(name), &u(desc))?
            .prepare_public_interface()?
            .invoke_interface(Some(object), args)
    }
    fn size<'vm>(vm: &'vm Jvm, list: &JavaRef<'vm>) -> java2rust_jvm::Result<'vm, i32> {
        interface(vm, list, "size", "()I", &[])?.into_int()
    }
    fn processed<'vm>(
        ctx: &JvmContext<'vm>,
        line: &JavaRef<'vm>,
        name: &str,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        let array = call(
            ctx,
            LINE,
            line,
            "getOptions",
            "()[Lorg/apache/commons/cli/Option;",
            &[],
        )?
        .into_reference()?
        .unwrap();
        for index in 0..ctx.vm.array_length(Some(&array))? {
            let object = ctx.vm.object_array_get(Some(&array), index)?.unwrap();
            let key = call(ctx, OPTION, &object, "getOpt", "()Ljava/lang/String;", &[])?
                .into_reference()?
                .unwrap();
            if ctx.vm.string_units(&key)? == u(name) {
                return Ok(object);
            }
        }
        panic!("missing observed processed option");
    }
    fn thrown<'vm>(
        vm: &'vm Jvm,
        result: java2rust_jvm::Result<'vm, JavaRef<'vm>>,
        class_name: &str,
    ) -> java2rust_jvm::Result<'vm, JavaRef<'vm>> {
        match result {
            Err(Error::Java(error)) => {
                assert_eq!(vm.class_name(&vm.class_of(&error)?)?, u(class_name));
                Ok(error)
            }
            other => panic!("expected actual Java parse exception: {other:?}"),
        }
    }
    pub fn run() {
        let mut vm = Jvm::start("", true).unwrap();
        for binary in [
            OPTIONS,
            PARSER,
            LINE,
            OPTION,
            "org.apache.commons.cli.PublicParseOracle",
        ] {
            assert!(
                matches!(vm.load_class(&u(binary), false), Err(Error::Java(_))),
                "no original Source algorithms on runtime classpath"
            );
        }
        with_selected_jvm_callbacks(&vm, |ctx| {
            let parser = vm
                .declared_constructor(class(ctx, PARSER), &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let configuration = options(ctx)?;
            let raw = vm.new_string(&u("raw"))?;
            let number = vm.new_string(&u("-3"))?;
            let input = words(
                &vm,
                &["-r", "yes", "-v", "--output", "raw", "-n", "-3", "tail"],
            )?;
            vm.object_array_set(Some(&input), 4, Some(&raw))?;
            vm.object_array_set(Some(&input), 6, Some(&number))?;
            let first = parse(ctx, &parser, &configuration, Some(&input), ParseMode::Plain)?;
            println!(
                "normal={}:{}:{}:{}",
                has(ctx, &first, "v")?,
                hex(&vm, query(ctx, &first, "o")?.as_ref())?,
                hex(&vm, query(ctx, &first, "n")?.as_ref())?,
                values(&vm, Some(&args(ctx, &first)?))?
            );
            let canonical = option(ctx, &configuration, "o")?;
            let parsed = processed(ctx, &first, "o")?;
            let canonical_values = list(ctx, &canonical)?;
            let parsed_values = list(ctx, &parsed)?;
            println!(
                "aliases={}:{}:{}:{}:{}",
                !vm.same(Some(&parsed), Some(&canonical))?,
                !vm.same(Some(&parsed_values), Some(&canonical_values))?,
                vm.same(query(ctx, &first, "o")?.as_ref(), Some(&raw))?,
                vm.same(query(ctx, &first, "n")?.as_ref(), Some(&number))?,
                size(&vm, &canonical_values)?
            );
            let inline = words(&vm, &["--required=two", "--output=\"B\""])?;
            let second = parse(
                ctx,
                &parser,
                &configuration,
                Some(&inline),
                ParseMode::Plain,
            )?;
            println!(
                "reuse={}:{}:{}:{}:{}:{}",
                !vm.same(Some(&first), Some(&second))?,
                has(ctx, &second, "v")?,
                hex(&vm, query(ctx, &second, "n")?.as_ref())?,
                hex(&vm, query(ctx, &second, "o")?.as_ref())?,
                hex(&vm, query(ctx, &first, "o")?.as_ref())?,
                size(&vm, &canonical_values)?
            );
            let arg_list = call(ctx, LINE, &first, "getArgList", "()Ljava/util/List;", &[])?
                .into_reference()?
                .unwrap();
            let late = vm.new_string(&u("late"))?;
            interface(
                &vm,
                &arg_list,
                "add",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&late))],
            )?
            .into_boolean()?;
            interface(
                &vm,
                &parsed_values,
                "add",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(None)],
            )?
            .into_boolean()?;
            let all_values = call(
                ctx,
                LINE,
                &first,
                "getOptionValues",
                "(Lorg/apache/commons/cli/Option;)[Ljava/lang/String;",
                &[A::Reference(Some(&parsed))],
            )?
            .into_reference()?;
            println!(
                "mutable={}:{}:{}:{}",
                values(&vm, Some(&args(ctx, &first)?))?,
                values(&vm, all_values.as_ref())?,
                values(&vm, Some(&args(ctx, &second)?))?,
                size(&vm, &canonical_values)?
            );
            let unknown = words(&vm, &["--unknown"])?;
            let error = thrown(
                &vm,
                parse(
                    ctx,
                    &parser,
                    &configuration,
                    Some(&unknown),
                    ParseMode::Plain,
                ),
                "org.apache.commons.cli.UnrecognizedOptionException",
            )?;
            let bad_option = call(
                ctx,
                "org.apache.commons.cli.UnrecognizedOptionException",
                &error,
                "getOption",
                "()Ljava/lang/String;",
                &[],
            )?
            .into_reference()?;
            println!(
                "unknown={}:{}",
                hex(&vm, vm.throwable_message(&error)?.as_ref())?,
                hex(&vm, bad_option.as_ref())?
            );
            let missing = words(&vm, &["-r", "yes", "-o"])?;
            let error = thrown(
                &vm,
                parse(
                    ctx,
                    &parser,
                    &configuration,
                    Some(&missing),
                    ParseMode::Plain,
                ),
                "org.apache.commons.cli.MissingArgumentException",
            )?;
            let missing_option = call(
                ctx,
                "org.apache.commons.cli.MissingArgumentException",
                &error,
                "getOption",
                "()Lorg/apache/commons/cli/Option;",
                &[],
            )?
            .into_reference()?
            .unwrap();
            let key = call(
                ctx,
                OPTION,
                &missing_option,
                "getOpt",
                "()Ljava/lang/String;",
                &[],
            )?
            .into_reference()?;
            println!(
                "missing-value={}:{}:{}",
                hex(&vm, vm.throwable_message(&error)?.as_ref())?,
                hex(&vm, key.as_ref())?,
                !vm.same(Some(&missing_option), Some(&canonical))?
            );
            let empty = words(&vm, &[])?;
            let error = thrown(
                &vm,
                parse(ctx, &parser, &configuration, Some(&empty), ParseMode::Plain),
                "org.apache.commons.cli.MissingOptionException",
            )?;
            let required = call(
                ctx,
                "org.apache.commons.cli.MissingOptionException",
                &error,
                "getMissingOptions",
                "()Ljava/util/List;",
                &[],
            )?
            .into_reference()?
            .unwrap();
            println!(
                "missing-required={}:{}",
                hex(&vm, vm.throwable_message(&error)?.as_ref())?,
                size(&vm, &required)?
            );
            let recovery = words(&vm, &["-r", "ok", "--output", "\"C\""])?;
            let recovered = parse(
                ctx,
                &parser,
                &configuration,
                Some(&recovery),
                ParseMode::Plain,
            )?;
            println!(
                "recovered={}:{}:{}",
                hex(&vm, query(ctx, &recovered, "o")?.as_ref())?,
                values(&vm, Some(&args(ctx, &recovered)?))?,
                has(ctx, &recovered, "v")?
            );
            let continued_input = words(&vm, &["-r", "yes", "tail", "-v"])?;
            let continued = parse(
                ctx,
                &parser,
                &configuration,
                Some(&continued_input),
                ParseMode::Plain,
            )?;
            let stopped_input = words(&vm, &["-r", "yes", "tail", "-v"])?;
            let stopped = parse(
                ctx,
                &parser,
                &configuration,
                Some(&stopped_input),
                ParseMode::Stop(true),
            )?;
            println!(
                "non-option={}:{}:{}:{}",
                has(ctx, &continued, "v")?,
                values(&vm, Some(&args(ctx, &continued)?))?,
                has(ctx, &stopped, "v")?,
                values(&vm, Some(&args(ctx, &stopped)?))?
            );
            let empty_options = vm
                .declared_constructor(class(ctx, OPTIONS), &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let nullable = parse(ctx, &parser, &empty_options, None, ParseMode::Plain)?;
            let no_options = call(
                ctx,
                LINE,
                &nullable,
                "getOptions",
                "()[Lorg/apache/commons/cli/Option;",
                &[],
            )?
            .into_reference()?
            .unwrap();
            println!(
                "null-array={}:{}",
                vm.array_length(Some(&no_options))?,
                vm.array_length(Some(&args(ctx, &nullable)?))?
            );
            let defaults = options(ctx)?;
            let existing = vm.new_string(&u("existing"))?;
            let default_option = option(ctx, &defaults, "o")?;
            let default_values = list(ctx, &default_option)?;
            interface(
                &vm,
                &default_values,
                "add",
                "(Ljava/lang/Object;)Z",
                &[A::Reference(Some(&existing))],
            )?
            .into_boolean()?;
            let properties_class = vm.load_class(&u("java.util.Properties"), false)?;
            let properties = vm
                .declared_constructor(&properties_class, &u("()V"))?
                .begin_birth()?
                .finish(&[])?;
            let set_property = vm.declared_method(
                &properties_class,
                &u("setProperty"),
                &u("(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;"),
            )?;
            for (key, value) in [
                ("r", "from-properties"),
                ("o", "ignored-new-property"),
                ("v", "yes"),
            ] {
                let key = vm.new_string(&u(key))?;
                let value = vm.new_string(&u(value))?;
                set_property
                    .invoke_virtual(
                        Some(&properties),
                        &[A::Reference(Some(&key)), A::Reference(Some(&value))],
                    )?
                    .into_reference()?;
            }
            let with_defaults = parse(
                ctx,
                &parser,
                &defaults,
                Some(&empty),
                ParseMode::Properties(&properties),
            )?;
            println!(
                "properties={}:{}:{}:{}:{}",
                hex(&vm, query(ctx, &with_defaults, "r")?.as_ref())?,
                hex(&vm, query(ctx, &with_defaults, "o")?.as_ref())?,
                has(ctx, &with_defaults, "v")?,
                vm.same(query(ctx, &with_defaults, "o")?.as_ref(), Some(&existing))?,
                size(&vm, &default_values)?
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
