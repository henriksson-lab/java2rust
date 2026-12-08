//! Install snapshot support only for selected native calls, after lowering.
//! Java method spellings alone cannot distinguish String.getBytes from source
//! methods or SQL/native facades with their own byte-array ABI.
use crate::rust_ir::visit_mut::{VisitMut, walk_expr, walk_stmt};
use crate::rust_ir::{RustExpr, RustFile, RustItem, RustStmt, RustType};

pub(crate) fn install_snapshot_support(file: &mut RustFile, lossless: bool, native_charset: bool) {
    #[derive(Default)]
    struct Uses {
        encoding: bool,
        decoding: bool,
        registry: bool,
        output_text: bool,
        writer_profiles: bool,
        base_state: bool,
        factories: bool,
    }
    impl Uses {
        fn slot_type(&mut self, ty: &RustType) {
            match ty {
                RustType::Named(name) => {
                    self.factories |= matches!(name.as_str(),
                        "JavaLocalCharsetWithFactories" | "JavaSyncCharsetWithFactories");
                }
                RustType::Option(element) | RustType::Ref { inner: element, .. } => self.slot_type(element),
                RustType::Generic { args, .. } => {
                    for argument in args { self.slot_type(argument); }
                }
                _ => {}
            }
        }
        fn function(&mut self, function: &mut crate::rust_ir::RustFunction) {
            for parameter in &function.params { self.slot_type(&parameter.ty); }
            if let Some(result) = &function.return_type { self.slot_type(result); }
            for statement in &mut function.body { self.visit_stmt(statement); }
        }
        fn path(&mut self, name: &str) {
            self.factories |= matches!(name, "JavaLocalCharsetWithFactories" | "JavaSyncCharsetWithFactories");
            self.base_state |= name == "java_charset_base_ensure_initialized";
            self.encoding |= name == "java_string_get_bytes_result";
            self.factories |= matches!(name,
                "java_string_get_bytes_with_charset_factories_result"
                | "java_string_from_retained_byte_array_with_charset_factories_result"
                | "java_string_from_retained_byte_array_range_with_charset_factories_result");
            self.output_text |= name == "java_to_string_name_result";
            self.decoding |= matches!(
                name,
                "java_string_from_byte_array_result"
                    | "java_string_from_byte_array_range_result"
                    | "java_string_from_byte_array_with_charset_result"
                    | "java_string_from_byte_array_range_with_charset_result"
            );
            self.registry |= matches!(
                name,
                "java_charset_for_name_result" | "java_charset_is_supported_result"
            );
        }
        fn raw(&mut self, text: &str) {
            // This marker belongs to the committed native facade recipe,
            // not a Java spelling or main-reachability test. Until typed
            // profile-factory selection is installed, keep its full closure.
            self.base_state |= text.contains("java_charset_base_ensure_initialized(")
                || text.contains("JavaLocalCharsetBaseState::new_result(")
                || text.contains("JavaSyncCharsetBaseState::new_result(");
            self.writer_profiles |= text
                .lines()
                .any(|line| line == "// java2rust-writer-encoder-factory-needed");
            for name in [
                "java_string_get_bytes_result",
                "java_string_get_bytes_with_charset_factories_result",
                "java_string_from_retained_byte_array_with_charset_factories_result",
                "java_string_from_retained_byte_array_range_with_charset_factories_result",
                "java_string_from_byte_array_result",
                "java_string_from_byte_array_range_result",
                "java_string_from_byte_array_with_charset_result",
                "java_string_from_byte_array_range_with_charset_result",
                "java_charset_for_name_result",
                "java_charset_is_supported_result",
                "java_to_string_name_result",
            ] {
                if text.contains(&format!("{name}(")) {
                    self.path(name);
                }
            }
            self.registry |= [
                "JavaNioCharsetCharset::for_name(",
                "JavaNioCharsetCharset::is_supported(",
            ]
            .iter()
            .any(|token| text.contains(token));
        }
    }
    impl VisitMut for Uses {
        fn visit_expr(&mut self, expr: &mut RustExpr) {
            match expr {
                RustExpr::Path(path) if path.len() == 1 => self.path(&path[0]),
                RustExpr::Path(path) if path.len() == 2 && path[1] == "from_source" => self.path(&path[0]),
                RustExpr::Path(path) if path.len() == 2
                    && matches!(path[0].as_str(), "JavaLocalCharsetBaseState" | "JavaSyncCharsetBaseState")
                    && path[1] == "new_result" => self.base_state = true,
                RustExpr::Path(path) if path.len() == 2 && path[0] == "ByteArrayOutputStream" => {
                    self.path(&path[1])
                }
                RustExpr::MethodCall { method, .. } if method == "java_to_string_name_result" => {
                    self.output_text = true
                }
                RustExpr::Path(path)
                    if path.len() == 2
                        && path[0] == "JavaNioCharsetCharset"
                        && matches!(path[1].as_str(), "for_name" | "is_supported") =>
                {
                    self.registry = true
                }
                // Opaque producer-generated adapters may contain selected native
                // calls. A generic function declaration is not this call token.
                RustExpr::Raw(text) => self.raw(text),
                _ => {}
            }
            walk_expr(self, expr);
        }
        fn visit_stmt(&mut self, stmt: &mut RustStmt) {
            if let RustStmt::Let { ty: Some(ty), .. } = stmt {
                self.slot_type(ty);
            }
            if let RustStmt::Raw(text) = stmt {
                self.raw(text);
            }
            walk_stmt(self, stmt);
        }
    }
    let mut uses = Uses::default();
    for item in &mut file.items {
        match item {
            RustItem::Struct(item) => {
                for field in &item.fields { uses.slot_type(&field.ty); }
                uses.base_state |= item.fields.iter().any(|field| matches!(
                    &field.ty, RustType::Named(name)
                        if matches!(name.as_str(), "JavaLocalCharsetBaseState" | "JavaSyncCharsetBaseState")
                ));
            }
            RustItem::Raw(text) => uses.raw(text),
            RustItem::Function(function) => uses.function(function),
            RustItem::Impl(implementation) => {
                for constant in &mut implementation.associated_consts {
                    uses.visit_expr(&mut constant.value);
                }
                for function in &mut implementation.functions { uses.function(function); }
            }
            _ => {}
        }
    }
    if !uses.encoding
        && !uses.decoding
        && !uses.registry
        && !uses.output_text
        && !uses.writer_profiles
        && !uses.base_state
        && !uses.factories
    {
        return;
    }
    let message = if lossless {
        "JavaString::from_payload(name.into_owned())"
    } else {
        "name.scalar_string().expect(\"raw UTF-16 requires the lossless String ABI\")"
    };
    let mut support =
        include_str!("java_string_charset.rs").replace("__JAVA_CHARSET_NAME_MESSAGE__", message);
    if uses.base_state {
        if !lossless {
            support.push_str("compile_error!(\"native Charset base requires the lossless String header ABI\");\n");
        } else { support.push_str(include_str!("java_charset_base_state.rs")); }
    }
    if uses.decoding {
        support.push_str(include_str!("java_string_byte_constructors.rs"));
    }
    if uses.output_text {
        let result = if lossless {
            "JavaString::from_units(units)"
        } else {
            "String::from_utf16(&units).expect(\"raw UTF-16 requires the lossless String ABI\")"
        };
        support.push_str(&format!(r#"
impl ByteArrayOutputStream {{
    pub fn java_to_string_name_result<C: JavaStringCharsetInput<Resolved = java_charset_runtime::Charset>>(&self, charset: C) -> Result<JavaString, JavaException> {{
        let resolved = charset.java_string_charset_resolve()?;
        let bytes = self.to_byte_array();
        let units = if bytes.is_empty() {{ Vec::new() }} else {{ resolved.java_string_decode(&bytes, 0..bytes.len())? }};
        Ok({result})
    }}
}}
"#));
    }
    if native_charset {
        let input = include_str!("java_string_native_charset_input.rs");
        let (descriptor, factories) = input
            .split_once("// java2rust-retained-charset-factory-input\n")
            .expect("separate native Charset input fragments");
        support.push_str(descriptor);
        if lossless && uses.factories {
            support.push_str(factories);
        }
    }
    if uses.factories && (!native_charset || !lossless) {
        support.push_str("compile_error!(\"compiled Charset factory conversion requires native Charset and lossless String support\");\n");
    }
    if uses.writer_profiles {
        support.push_str(include_str!("java_io_writer_charset.rs"));
    }
    if uses.registry {
        support.push_str(
            &include_str!("java_native_charset_registry.rs")
                .replace("__JAVA_CHARSET_NAME_MESSAGE__", message),
        );
    }
    // Package assembly distinguishes producer support from additional Java
    // declarations by its position before the primary source declaration.
    file.items.insert(0, RustItem::Raw(support));
}
