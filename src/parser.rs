mod initializer_role_syntax;
pub(crate) use initializer_role_syntax::{original_initializer_syntax, original_callable_body_syntax, InitializerSyntax};
use crate::diagnostics::{DiagnosticBag, Span};
use crate::java_ir::*;

#[cfg(test)]
mod expression_type_site_shape_contracts {
    use super::*;

    fn returned(source: &str) -> Expr {
        let parsed = parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let method = parsed.program.types[0].members.iter().find_map(|member| {
            if let Member::Method(method) = member {
                if method.name == "run" { return Some(method); }
            }
            None
        }).expect("original run method");
        let Stmt::Return(Some(value)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original returned expression");
        };
        value.clone()
    }

    #[test]
    fn cast_preserves_all_ordered_intersection_bounds_and_generic_components() {
        let value = returned("class Probe { Object run(Object value) { return (java.util.function.Function<java.nio.file.Path, String[]> & java.io.Serializable & Cloneable) value; } }");
        let Expr::Cast { ty: JavaType::Intersection(bounds), expr, .. } = value else {
            panic!("all original cast bounds must survive");
        };
        assert_eq!(bounds, vec![
            JavaType::Named { name: "java.util.function.Function".into(), args: vec![
                JavaType::Named { name: "java.nio.file.Path".into(), args: vec![] },
                JavaType::Array(Box::new(JavaType::String)),
            ] },
            JavaType::Named { name: "java.io.Serializable".into(), args: vec![] },
            JavaType::Named { name: "Cloneable".into(), args: vec![] },
        ]);
        assert_eq!(*expr, Expr::Var("value".into(), Default::default()));

        let single = returned("class Probe { Object run(Object value) { return (java.util.List<? extends String[]>[]) value; } }");
        let Expr::Cast { ty, .. } = single else { panic!("single array cast") };
        assert_eq!(ty, JavaType::Array(Box::new(JavaType::Named {
            name: "java.util.List".into(), args: vec![JavaType::Wildcard(Some(
                WildcardBound::Extends(Box::new(JavaType::Array(Box::new(JavaType::String)))),
            ))],
        })));
    }

    #[test]
    fn switch_yield_group_cannot_erase_a_statement_or_its_type_sites() {
        for statement in [
            "consume((String) value);",
            "String local = (String) value;",
            "{ consume((String) value); }",
            "if (n == 0) { consume((String) value); }",
            "class String {}",
        ] {
            let source = format!("class Probe {{ void consume(Object value) {{}} Object run(int n, Object value) {{ return switch (n) {{ default: {statement} yield (String) value; }}; }} }}");
            let Expr::Switch { cases, .. } = returned(&source) else { panic!("original switch") };
            assert_eq!(cases.len(), 1);
            let Expr::Unsupported { reason, span } = &cases[0].value else {
                panic!("statement prefix cannot be replaced by its later yield: {statement}");
            };
            assert!(reason.contains("statement-arm lowering"));
            assert!(span.end() > span.start());
            assert!(source[span.start()..span.end()].contains(statement.trim_end_matches(';')));
        }
    }

    #[test]
    fn switch_single_yield_and_label_only_fallthrough_remain_representable() {
        let value = returned("class Probe { Object run(int n, Object value) { return switch (n) { case 0: case 1: /* label */ yield /* value */ (String) value; default: yield null; }; } }");
        let Expr::Switch { cases, .. } = value else { panic!("original switch") };
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].labels.len(), 2);
        assert!(matches!(&cases[0].value, Expr::Cast { ty: JavaType::String, expr, .. }
            if matches!(expr.as_ref(), Expr::Var(name, _) if name == "value")));
        assert!(matches!(cases[1].value, Expr::Literal(Literal::Null)));
    }
}

#[derive(Debug, Clone)]
pub struct ParsedProgram {
    pub program: Program,
    pub diagnostics: DiagnosticBag,
    pub original_syntax: crate::original_java_authority::OriginalSyntaxIndex,
}

thread_local! {
    static CAPTURE_JVM_VALUE_ORIGINS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
struct ValueOriginMode(bool);
impl ValueOriginMode {
    fn enter(enabled: bool) -> Self {
        Self(CAPTURE_JVM_VALUE_ORIGINS.with(|mode| mode.replace(enabled)))
    }
}
impl Drop for ValueOriginMode {
    fn drop(&mut self) { CAPTURE_JVM_VALUE_ORIGINS.with(|mode| mode.set(self.0)); }
}
fn parsed_value_origin(span: Span, field: bool) -> crate::original_java_authority::ValueExprOrigin {
    if CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get) {
        if field { crate::original_java_authority::ValueExprOrigin::parsed_field(span) }
        else { crate::original_java_authority::ValueExprOrigin::parsed_name(span) }
    } else if field {
        crate::original_java_authority::ValueExprOrigin::parsed_native_field(span)
    } else {
        crate::original_java_authority::ValueExprOrigin::parsed_native_name(span)
    }
}
fn parsed_conditional_origin(span: Span) -> crate::original_java_authority::ConditionalExprOrigin {
    // Native producer replay also needs the original conditional syntax and
    // owning executable. Retaining this site grants no JVM VALUE-origin ABI.
    crate::original_java_authority::ConditionalExprOrigin::parsed(span)
}
fn parsed_class_literal_origin(span: Span) -> crate::original_java_authority::ClassLiteralExprOrigin {
    // A class literal's original TYPE site is needed by native Class identity
    // too. Retaining that syntax grants no JVM execution or VALUE-origin ABI.
    crate::original_java_authority::ClassLiteralExprOrigin::parsed(span)
}
fn parsed_enhanced_for_origin(span: Span) -> crate::original_java_authority::EnhancedForOrigin {
    if CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get) {
        crate::original_java_authority::EnhancedForOrigin::parsed(span)
    } else { Default::default() }
}
fn parsed_type_operation_origin(span: Span, kind: crate::original_java_authority::TypeOperationKind) -> crate::original_java_authority::TypeOperationExprOrigin {
    // Native checked casts need their original operator site too. Syntax
    // provenance grants neither JVM VALUE capture nor an executable backend.
    crate::original_java_authority::TypeOperationExprOrigin::parsed(span, kind)
}
/// Native parsing retains value-based name/member equality. Field-use identity
/// is enabled explicitly by the JVM compiler and its independent source replay.
pub fn parse_java_source(source: &str) -> ParsedProgram {
    parse_java_source_in_mode(source, false)
}
pub(crate) fn parse_java_source_for_jvm(source: &str) -> ParsedProgram {
    parse_java_source_in_mode(source, true)
}
/// Return a genuine raw parser image only when its complete Program equals
/// the supplied raw input. No optional origin is stripped to obtain a match.
/// If the two images are indistinguishable, prefer the legacy Native policy.
pub(crate) fn parse_exact_original(source: &str, current: &Program) -> Option<ParsedProgram> {
    let native = parse_java_source(source);
    if !native.diagnostics.has_errors() && crate::original_java_authority::exact_program_image(&native.program,current) { return Some(native); }
    let jvm = parse_java_source_for_jvm(source);
    (!jvm.diagnostics.has_errors() && crate::original_java_authority::exact_program_image(&jvm.program,current)).then_some(jvm)
}
fn parse_java_source_in_mode(source: &str, value_origins: bool) -> ParsedProgram {
    let _mode = ValueOriginMode::enter(value_origins);
    let mut diagnostics = DiagnosticBag::new();
    let normalized = match crate::java_literal::normalize_unicode_escape_spelling(source) {
        Ok(normalized) => normalized,
        Err(reason) => {
            diagnostics.error("java_unicode_escape", reason);
            return ParsedProgram {
                program: Program::default(),
                diagnostics,
                original_syntax: Default::default(),
            };
        }
    };
    let Some(mut tree) = parse_tree(normalized.source.as_ref(), &mut diagnostics) else {
        return ParsedProgram {
            program: Program::default(),
            diagnostics,
            original_syntax: Default::default(),
        };
    };
    normalized.restore_tree_ranges(&mut tree);
    let root = tree.root_node();
    let mut original_syntax = crate::original_java_authority::OriginalSyntaxIndex::capture(root, source);
    original_syntax.set_value_origin_capture(value_origins);
    collect_syntax_diagnostics(root, &mut diagnostics);

    let imports = parse_imports(root, source);
    let mut types = parse_top_level_types(root, source, &mut diagnostics);
    qualify_java_sql_imported_types(&mut types, &imports);
    let package = parse_package(root, source);
    crate::java_naming::record_source_type_names(package.as_deref(), &mut types);
    original_syntax.attach_members(&mut types);

    ParsedProgram {
        program: Program { initializer_type_context: None,
            package,
            imports,
            types,
        },
        diagnostics,
        original_syntax,
    }
}

fn parse_tree(source: &str, diagnostics: &mut DiagnosticBag) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .expect("load tree-sitter-java");
    let tree = parser.parse(source, None);
    if tree.is_none() {
        diagnostics.error("parse_tree_sitter", "tree-sitter failed to parse source");
    }
    tree
}

/// Inspect the original syntax even inside a body that ordinary IR lowering
/// cannot express. A same-spelling local is a conservative possible write.
pub(crate) fn original_source_may_rebind_field(source: &str, field: &str) -> Option<bool> {
    let decode = |text| String::from_utf16(&crate::java_literal::unicode_units(text).ok()?).ok();
    let field = decode(field)?;
    let decoded;
    let source = if source.contains("\\u") {
        decoded = decode(source)?;
        &decoded
    } else {
        source
    };
    if !source.contains(&field) {
        return Some(false);
    }

    fn terminal_field(node: tree_sitter::Node<'_>) -> Option<Option<tree_sitter::Node<'_>>> {
        match node.kind() {
            "identifier" => Some(Some(node)),
            "field_access" => Some(Some(node.child_by_field_name("field")?)),
            "array_access" => Some(None),
            "parenthesized_expression" => {
                let mut cursor = node.walk();
                let mut values = node.named_children(&mut cursor).filter(|child| !child.is_extra());
                let value = values.next()?;
                values.next().is_none().then(|| terminal_field(value)).flatten()
            }
            _ => None,
        }
    }

    let mut diagnostics = DiagnosticBag::new();
    let tree = parse_tree(source, &mut diagnostics)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let target = match node.kind() {
            "assignment_expression" => Some(node.child_by_field_name("left")?),
            "update_expression" => {
                let mut cursor = node.walk();
                Some(node.named_children(&mut cursor).find(|child| !child.is_extra())?)
            }
            _ => None,
        };
        if let Some(target) = target
            && let Some(name) = terminal_field(target)?
            && source.get(name.byte_range())? == field
        {
            return Some(true);
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor).filter(|child| !child.is_extra()));
    }
    Some(false)
}

/// Recover a local's original spelling before Rust identifier normalization.
pub(crate) fn original_local_declarator_name(source: &str, declarator: Span) -> Option<String> {
    let mut diagnostics = DiagnosticBag::new();
    let tree = parse_tree(source, &mut diagnostics)?;
    let root = tree.root_node();
    if root.has_error() { return None; }
    let node = root.descendant_for_byte_range(declarator.start(), declarator.end())?;
    if node.kind() != "variable_declarator"
        || node.start_byte() != declarator.start() || node.end_byte() != declarator.end()
    {
        return None;
    }
    let name = node.child_by_field_name("name")?;
    source.get(name.byte_range()).map(str::to_owned)
}

/// Count raw spelling candidates even in source that ordinary lowering skips.
/// A same-named local or member is intentionally counted as a possible use.
pub(crate) fn original_source_identifier_count(source: &str, name: &str) -> Option<usize> {
    let decode = |text| String::from_utf16(&crate::java_literal::unicode_units(text).ok()?).ok();
    let name = decode(name)?;
    let decoded;
    let source = if source.contains("\\u") {
        decoded = decode(source)?;
        &decoded
    } else {
        source
    };
    if !source.contains(&name) {
        return Some(0);
    }

    let mut diagnostics = DiagnosticBag::new();
    let tree = parse_tree(source, &mut diagnostics)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }

    let mut count = 0;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if matches!(node.kind(), "identifier" | "type_identifier")
            && source.get(node.byte_range())? == name
        {
            count += 1;
        }
        let mut cursor = node.walk();
        pending.extend(node.named_children(&mut cursor).filter(|child| !child.is_extra()));
    }
    Some(count)
}

fn parse_package(root: tree_sitter::Node, source: &str) -> Option<String> {
    named_children(root)
        .into_iter()
        .find(|node| node.kind() == "package_declaration")
        .map(|node| {
            let raw = text(node, source).trim();
            raw.rsplit_once("package")
                .map(|(_, package)| package)
                .unwrap_or(raw)
                .trim()
                .trim_end_matches(';')
                .trim()
                .to_string()
        })
}

fn parse_imports(root: tree_sitter::Node, source: &str) -> Vec<ImportDecl> {
    named_children(root)
        .into_iter()
        .filter(|node| node.kind() == "import_declaration")
        .map(|node| {
            let raw = text(node, source);
            let raw = raw
                .trim()
                .trim_start_matches("import")
                .trim()
                .trim_end_matches(';')
                .trim();
            let (is_static, path) = raw
                .strip_prefix("static ")
                .map(|path| (true, path.trim()))
                .unwrap_or((false, raw));
            ImportDecl {
                path: path.trim_end_matches(".*").to_string(),
                is_static,
                is_wildcard: path.ends_with(".*"),
            }
        })
        .collect()
}

fn qualify_java_sql_imported_types(types: &mut [TypeDecl], imports: &[ImportDecl]) {
    let imported = JavaSqlImports::from_imports(imports);
    let imported = imported.without_names(types.iter().map(|ty| ty.name.as_str()));
    if imported.is_empty() {
        return;
    }
    for ty in types {
        qualify_java_sql_type_decl(ty, &imported);
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct JavaSqlImports {
    wildcard: bool,
    connection: bool,
    statement: bool,
    prepared_statement: bool,
    result_set: bool,
    result_set_metadata: bool,
    database_metadata: bool,
    sql_exception: bool,
    driver_manager: bool,
}

impl JavaSqlImports {
    fn without_names<'a>(self, names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut scoped = if self.wildcard {
            Self {
                wildcard: false,
                connection: true,
                statement: true,
                prepared_statement: true,
                result_set: true,
                result_set_metadata: true,
                database_metadata: true,
                sql_exception: true,
                driver_manager: true,
            }
        } else {
            self
        };
        for name in names {
            match name {
                "Connection" => scoped.connection = false,
                "Statement" => scoped.statement = false,
                "PreparedStatement" => scoped.prepared_statement = false,
                "ResultSet" => scoped.result_set = false,
                "ResultSetMetaData" => scoped.result_set_metadata = false,
                "DatabaseMetaData" => scoped.database_metadata = false,
                "SQLException" => scoped.sql_exception = false,
                "DriverManager" => scoped.driver_manager = false,
                _ => {}
            }
        }
        scoped
    }

    fn from_imports(imports: &[ImportDecl]) -> Self {
        let mut imported = Self::default();
        for import in imports.iter().filter(|import| !import.is_static) {
            if import.is_wildcard && import.path == "java.sql" {
                imported.wildcard = true;
                continue;
            }
            match import.path.as_str() {
                "java.sql.Connection" => imported.connection = true,
                "java.sql.Statement" => imported.statement = true,
                "java.sql.PreparedStatement" => imported.prepared_statement = true,
                "java.sql.ResultSet" => imported.result_set = true,
                "java.sql.ResultSetMetaData" => imported.result_set_metadata = true,
                "java.sql.DatabaseMetaData" => imported.database_metadata = true,
                "java.sql.SQLException" => imported.sql_exception = true,
                "java.sql.DriverManager" => imported.driver_manager = true,
                _ => {}
            }
        }
        imported
    }

    fn is_empty(self) -> bool {
        !self.wildcard
            && !self.connection
            && !self.statement
            && !self.prepared_statement
            && !self.result_set
            && !self.result_set_metadata
            && !self.database_metadata
            && !self.sql_exception
            && !self.driver_manager
    }

    fn qualify(self, name: &str) -> Option<&'static str> {
        match name {
            "Connection" if self.wildcard || self.connection => Some("java.sql.Connection"),
            "Statement" if self.wildcard || self.statement => Some("java.sql.Statement"),
            "PreparedStatement" if self.wildcard || self.prepared_statement => {
                Some("java.sql.PreparedStatement")
            }
            "ResultSet" if self.wildcard || self.result_set => Some("java.sql.ResultSet"),
            "ResultSetMetaData" if self.wildcard || self.result_set_metadata => {
                Some("java.sql.ResultSetMetaData")
            }
            "DatabaseMetaData" if self.wildcard || self.database_metadata => {
                Some("java.sql.DatabaseMetaData")
            }
            "SQLException" if self.wildcard || self.sql_exception => Some("java.sql.SQLException"),
            "DriverManager" if self.wildcard || self.driver_manager => {
                Some("java.sql.DriverManager")
            }
            _ => None,
        }
    }
}

fn qualify_java_sql_type_decl(ty: &mut TypeDecl, imported: &JavaSqlImports) {
    let imported = imported.without_names(
        ty.type_params
            .iter()
            .map(String::as_str)
            .chain(std::iter::once(ty.name.as_str()))
            .chain(ty.members.iter().filter_map(|member| match member {
                Member::Type(nested) => Some(nested.name.as_str()),
                _ => None,
            })),
    );
    let imported = &imported;
    for bound in &mut ty.type_param_bounds {
        if let Some(bound) = bound {
            qualify_java_sql_type(bound, imported);
        }
    }
    for member in &mut ty.members {
        qualify_java_sql_member(member, imported);
    }
}

fn qualify_java_sql_member(member: &mut Member, imported: &JavaSqlImports) {
    match member {
        Member::Field(field) => {
            qualify_java_sql_type(&mut field.ty, imported);
            if let Some(initializer) = &mut field.initializer {
                qualify_java_sql_expr(initializer, imported);
            }
        }
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
            let imported = imported.without_names(method.type_params.iter().map(String::as_str));
            let imported = &imported;
            for bound in &mut method.type_param_bounds {
                if let Some(bound) = bound {
                    qualify_java_sql_type(bound, imported);
                }
            }
            qualify_java_sql_type(&mut method.return_type, imported);
            for thrown in &mut method.throws {
                qualify_java_sql_type(thrown, imported);
            }
            for param in &mut method.params {
                qualify_java_sql_type(&mut param.ty, imported);
            }
            if let Some(body) = &mut method.body {
                qualify_java_sql_block(body, imported);
            }
        }
        Member::Constructor(ctor) => {
            let imported = imported.without_names(ctor.type_params.iter().map(String::as_str));
            let imported = &imported;
            for bound in &mut ctor.type_param_bounds {
                if let Some(bound) = bound {
                    qualify_java_sql_type(bound, imported);
                }
            }
            for thrown in &mut ctor.throws {
                qualify_java_sql_type(thrown, imported);
            }
            for param in &mut ctor.params {
                qualify_java_sql_type(&mut param.ty, imported);
            }
            if let Some(body) = &mut ctor.body {
                qualify_java_sql_block(body, imported);
            }
        }
        Member::Type(nested) => qualify_java_sql_type_decl(nested, imported),
        Member::Unsupported { .. } => {}
    }
}

fn qualify_java_sql_block(block: &mut Block, imported: &JavaSqlImports) {
    let mut scoped = *imported;
    for stmt in &mut block.statements {
        if let Stmt::LocalType(ty) = stmt {
            scoped = scoped.without_names([ty.name.as_str()]);
        }
        qualify_java_sql_stmt(stmt, &scoped);
    }
}

fn qualify_java_sql_stmt(stmt: &mut Stmt, imported: &JavaSqlImports) {
    match stmt {
        Stmt::VarDecl {
            ty, initializer, ..
        } => {
            qualify_java_sql_type(ty, imported);
            if let Some(initializer) = initializer {
                qualify_java_sql_expr(initializer, imported);
            }
        }
        Stmt::Assign { target, value } => {
            qualify_java_sql_expr(target, imported);
            qualify_java_sql_expr(value, imported);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            qualify_java_sql_expr(expr, imported);
        }
        Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            qualify_java_sql_expr(condition, imported);
            qualify_java_sql_block(then_block, imported);
            if let Some(else_block) = else_block {
                qualify_java_sql_block(else_block, imported);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            qualify_java_sql_expr(condition, imported);
            qualify_java_sql_block(body, imported);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for init in init {
                qualify_java_sql_stmt(init, imported);
            }
            if let Some(condition) = condition {
                qualify_java_sql_expr(condition, imported);
            }
            for update in update {
                qualify_java_sql_expr(update, imported);
            }
            qualify_java_sql_block(body, imported);
        }
        Stmt::EnhancedFor {
            var_type,
            iterable,
            body,
            ..
        } => {
            qualify_java_sql_type(var_type, imported);
            qualify_java_sql_expr(iterable, imported);
            qualify_java_sql_block(body, imported);
        }
        Stmt::Switch { selector, cases } => {
            qualify_java_sql_expr(selector, imported);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        qualify_java_sql_expr(expr, imported);
                    }
                }
                for stmt in &mut case.statements {
                    qualify_java_sql_stmt(stmt, imported);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                qualify_java_sql_stmt(resource, imported);
            }
            qualify_java_sql_block(body, imported);
            for catch in catches {
                for ty in &mut catch.types {
                    qualify_java_sql_type(ty, imported);
                }
                qualify_java_sql_block(&mut catch.body, imported);
            }
            if let Some(finally_block) = finally_block {
                qualify_java_sql_block(finally_block, imported);
            }
        }
        Stmt::LocalType(ty) => qualify_java_sql_type_decl(ty, imported),
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                qualify_java_sql_expr(arg, imported);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            qualify_java_sql_block(block, imported)
        }
    }
}

fn qualify_java_sql_expr(expr: &mut Expr, imported: &JavaSqlImports) {
    match expr {
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => qualify_java_sql_expr(receiver, imported),
        Expr::ArrayAccess(array, index) => {
            qualify_java_sql_expr(array, imported);
            qualify_java_sql_expr(index, imported);
        }
        Expr::ArrayCreation {
            element_type,
            dimensions,
            initializer,
        } => {
            qualify_java_sql_type(element_type, imported);
            for dimension in dimensions {
                qualify_java_sql_expr(dimension, imported);
            }
            if let Some(initializer) = initializer {
                for element in initializer {
                    qualify_java_sql_expr(element, imported);
                }
            }
        }
        Expr::ArrayInitializer(elements) => {
            for element in elements {
                qualify_java_sql_expr(element, imported);
            }
        }
        Expr::Binary { left, right, .. } => {
            qualify_java_sql_expr(left, imported);
            qualify_java_sql_expr(right, imported);
        }
        Expr::Unary { expr, .. } => qualify_java_sql_expr(expr, imported),
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            qualify_java_sql_expr(condition, imported);
            qualify_java_sql_expr(then_expr, imported);
            qualify_java_sql_expr(else_expr, imported);
        }
        Expr::Switch { selector, cases } => {
            qualify_java_sql_expr(selector, imported);
            for case in cases {
                for label in &mut case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        qualify_java_sql_expr(expr, imported);
                    }
                }
                qualify_java_sql_expr(&mut case.value, imported);
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                qualify_java_sql_expr(receiver, imported);
            }
            for arg in args {
                qualify_java_sql_expr(arg, imported);
            }
        }
        Expr::New { ty, args, body, .. } => {
            qualify_java_sql_type(ty, imported);
            for arg in args {
                qualify_java_sql_expr(arg, imported);
            }
            if let Some(body) = body {
                for member in body {
                    qualify_java_sql_member(member, imported);
                }
            }
        }
        Expr::Cast { ty, expr, .. } | Expr::InstanceOf { expr, ty, .. } => {
            qualify_java_sql_type(ty, imported);
            qualify_java_sql_expr(expr, imported);
        }
        Expr::Lambda { params, body, .. } => {
            for param in params {
                if let Some(ty) = &mut param.ty {
                    qualify_java_sql_type(ty, imported);
                }
            }
            match body {
                LambdaBody::Expr(expr) => qualify_java_sql_expr(expr, imported),
                LambdaBody::Block(block) => qualify_java_sql_block(block, imported),
            }
        }
        Expr::MethodReference { .. } => {}
        Expr::ClassLiteral(ty, _) => qualify_java_sql_type(ty, imported),
    }
}

fn qualify_java_sql_type(ty: &mut JavaType, imported: &JavaSqlImports) {
    match ty {
        JavaType::Array(inner) | JavaType::Nullable(inner) => qualify_java_sql_type(inner, imported),
        JavaType::Intersection(bounds) => {
            for bound in bounds {
                qualify_java_sql_type(bound, imported);
            }
        }
        JavaType::Named { name, args } => {
            if let Some(qualified) = imported.qualify(name) {
                *name = qualified.to_string();
            }
            for arg in args {
                qualify_java_sql_type(arg, imported);
            }
        }
        JavaType::Wildcard(Some(bound)) => match bound {
            WildcardBound::Extends(inner) | WildcardBound::Super(inner) => {
                qualify_java_sql_type(inner, imported);
            }
        },
        JavaType::Void
        | JavaType::Primitive(_)
        | JavaType::String
        | JavaType::Wildcard(None)
        | JavaType::Unknown(_) => {}
    }
}

fn parse_top_level_types(
    root: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Vec<TypeDecl> {
    let mut types = Vec::new();
    for node in named_children(root) {
        match node.kind() {
            "class_declaration" => types.push(parse_class_decl(node, source, diagnostics)),
            "interface_declaration" => types.push(parse_interface_decl(node, source, diagnostics)),
            "enum_declaration" => types.push(parse_enum_decl(node, source, diagnostics)),
            "record_declaration" => types.push(parse_record_decl(node, source, diagnostics)),
            "annotation_type_declaration" => {
                types.push(parse_annotation_type_decl(node, source, diagnostics));
            }
            _ => {}
        }
    }
    if types.is_empty() && has_non_package_declaration(root) {
        diagnostics.error("parse_no_class", "no top-level class found");
    }
    types
}

fn has_non_package_declaration(root: tree_sitter::Node) -> bool {
    named_children(root).into_iter().any(|node| {
        !matches!(
            node.kind(),
            "package_declaration" | "import_declaration" | "line_comment" | "block_comment"
        )
    })
}

fn unsupported_member_for_node(node: tree_sitter::Node) -> Option<Member> {
    if matches!(node.kind(), "line_comment" | "block_comment") {
        return None;
    }
    Some(Member::Unsupported {
        reason: format!("unsupported member node: {}", node.kind()),
        span: span(node),
    })
}

fn parse_class_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> TypeDecl {
    let name = field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string());
    let extends = node
        .child_by_field_name("superclass")
        .map(|superclass| type_name_text(superclass, source));
    let implements = node
        .child_by_field_name("interfaces")
        .map(|interfaces| parse_type_name_list(interfaces, source))
        .unwrap_or_default();

    let mut members = Vec::new();
    let mut static_init_blocks = Vec::new();
    if let Some(body) = node.child_by_field_name("body") {
        for child in named_children(body) {
            match child.kind() {
                "field_declaration" => members.extend(parse_field_decl(child, source)),
                "block" => members.push(Member::InstanceInitializer(
                    parse_instance_initializer(child, source, diagnostics),
                )),
                "static_initializer" => {
                    // Record the position so class initialization can run field
                    // initializers and static blocks in textual order.
                    static_init_blocks.push(crate::java_ir::StaticInitBlock {
                        member_index: members.len(),
                        block: parse_static_initializer_block(child, source, diagnostics),
                    });
                }
                "constructor_declaration" => {
                    members.push(Member::Constructor(parse_constructor_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "method_declaration" => {
                    members.push(Member::Method(parse_method_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "class_declaration" => {
                    members.push(Member::Type(parse_class_decl(child, source, diagnostics)));
                }
                "interface_declaration" => {
                    members.push(Member::Type(parse_interface_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "enum_declaration" => {
                    members.push(Member::Type(parse_enum_decl(child, source, diagnostics)));
                }
                "record_declaration" => {
                    members.push(Member::Type(parse_record_decl(child, source, diagnostics)));
                }
                "annotation_type_declaration" => {
                    members.push(Member::Type(parse_annotation_type_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                _ => {
                    if let Some(member) = unsupported_member_for_node(child) {
                        members.push(member);
                    }
                }
            }
        }
    }

    TypeDecl {
        source_names: None,
        original_declaration: None,
            compiler_anonymous_origin: None,
        kind: TypeKind::Class,
        name,
        type_params: parse_type_parameter_names(node, source),
        type_param_bounds: parse_type_parameter_bounds(node, source),
        modifiers: parse_modifiers(node, source),
        extends,
        implements,
        permits: parse_permits(node, source),
        members,
        static_init_blocks,
        span: span(node),
    }
}

fn parse_interface_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> TypeDecl {
    let mut members = Vec::new();
    if let Some(body) = node.child_by_field_name("body") {
        for child in named_children(body) {
            match child.kind() {
                "constant_declaration" | "field_declaration" => {
                    members.extend(parse_field_decl(child, source));
                }
                "method_declaration" => {
                    members.push(Member::Method(parse_interface_method_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "class_declaration" => {
                    members.push(Member::Type(parse_class_decl(child, source, diagnostics)));
                }
                "interface_declaration" => {
                    members.push(Member::Type(parse_interface_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "enum_declaration" => {
                    members.push(Member::Type(parse_enum_decl(child, source, diagnostics)));
                }
                "record_declaration" => {
                    members.push(Member::Type(parse_record_decl(child, source, diagnostics)));
                }
                "annotation_type_declaration" => {
                    members.push(Member::Type(parse_annotation_type_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                _ => {
                    if let Some(member) = unsupported_member_for_node(child) {
                        members.push(member);
                    }
                }
            }
        }
    }

    let mut super_interfaces = node
        .child_by_field_name("interfaces")
        .map(|interfaces| parse_type_name_list(interfaces, source))
        .or_else(|| {
            named_children(node)
                .into_iter()
                .find(|child| child.kind() == "extends_interfaces")
                .map(|interfaces| parse_type_name_list(interfaces, source))
        })
        .unwrap_or_default();
    let extends = super_interfaces.first().cloned();
    if !super_interfaces.is_empty() {
        super_interfaces.remove(0);
    }

    TypeDecl {
        source_names: None,
        original_declaration: None,
            compiler_anonymous_origin: None,
        static_init_blocks: Vec::new(),
        kind: TypeKind::Interface,
        name: field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string()),
        type_params: parse_type_parameter_names(node, source),
        type_param_bounds: parse_type_parameter_bounds(node, source),
        modifiers: parse_modifiers(node, source),
        extends,
        implements: super_interfaces,
        permits: parse_permits(node, source),
        members,
        span: span(node),
    }
}

fn parse_enum_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> TypeDecl {
    let name = field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string());
    let mut members = Vec::new();
    let mut static_init_blocks = Vec::new();
    if let Some(body) = node.child_by_field_name("body") {
        for child in named_children(body) {
            parse_enum_member_node(
                child,
                &name,
                source,
                diagnostics,
                &mut members,
                &mut static_init_blocks,
            );
        }
    }

    TypeDecl {
        source_names: None,
        original_declaration: None,
            compiler_anonymous_origin: None,
        static_init_blocks,
        kind: TypeKind::Enum,
        name,
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        modifiers: parse_modifiers(node, source),
        extends: None,
        implements: node
            .child_by_field_name("interfaces")
            .map(|interfaces| parse_type_name_list(interfaces, source))
            .unwrap_or_default(),
        permits: Vec::new(),
        members,
        span: span(node),
    }
}

fn parse_record_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> TypeDecl {
    let name = field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string());
    let components = node
        .child_by_field_name("parameters")
        .map(|params| parse_params_node(params, source))
        .unwrap_or_default();
    let mut members = components
        .iter()
        .flat_map(|component| record_component_members(component, node))
        .collect::<Vec<_>>();
    let mut has_canonical_constructor = false;

    if let Some(body) = node.child_by_field_name("body") {
        for child in named_children(body) {
            match child.kind() {
                "field_declaration" => members.extend(parse_field_decl(child, source)),
                "constructor_declaration" => {
                    let constructor = parse_constructor_decl(child, source, diagnostics);
                    has_canonical_constructor |=
                        record_constructor_is_canonical(&constructor, &components);
                    members.push(Member::Constructor(constructor));
                }
                "compact_constructor_declaration" => {
                    has_canonical_constructor = true;
                    members.push(Member::Constructor(record_canonical_constructor_decl(
                        &name,
                        &components,
                        Some(child),
                        source,
                        diagnostics,
                    )));
                }
                "method_declaration" => {
                    members.push(Member::Method(parse_method_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "class_declaration" => {
                    members.push(Member::Type(parse_class_decl(child, source, diagnostics)));
                }
                "interface_declaration" => {
                    members.push(Member::Type(parse_interface_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                "enum_declaration" => {
                    members.push(Member::Type(parse_enum_decl(child, source, diagnostics)));
                }
                "record_declaration" => {
                    members.push(Member::Type(parse_record_decl(child, source, diagnostics)));
                }
                "annotation_type_declaration" => {
                    members.push(Member::Type(parse_annotation_type_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                _ => {
                    if let Some(member) = unsupported_member_for_node(child) {
                        members.push(member);
                    }
                }
            }
        }
    }
    if !has_canonical_constructor {
        members.push(Member::Constructor(record_canonical_constructor_decl(
            &name,
            &components,
            None,
            source,
            diagnostics,
        )));
    }

    TypeDecl {
        source_names: None,
        original_declaration: None,
            compiler_anonymous_origin: None,
        static_init_blocks: Vec::new(),
        kind: TypeKind::Record,
        name,
        type_params: parse_type_parameter_names(node, source),
        type_param_bounds: parse_type_parameter_bounds(node, source),
        modifiers: parse_modifiers(node, source),
        extends: None,
        implements: node
            .child_by_field_name("interfaces")
            .map(|interfaces| parse_type_name_list(interfaces, source))
            .unwrap_or_default(),
        permits: Vec::new(),
        members,
        span: span(node),
    }
}

fn record_component_members(component: &Param, node: tree_sitter::Node) -> Vec<Member> {
    let field = Member::Field(FieldDecl {
            original_type_use: None,
        name: component.name.clone(),
        ty: component.ty.clone(),
        modifiers: vec![Modifier::Private, Modifier::Final],
        initializer: None,
        span: span(node),
    });
    let accessor = Member::Method(MethodDecl {
            original_type_context: None,
        name: component.name.clone(),
        rust_name: None,
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        return_type: component.ty.clone(),
        throws: Vec::new(),
        params: Vec::new(),
        modifiers: vec![Modifier::Public],
        body: Some(Block {
            statements: vec![Stmt::Return(Some(Expr::FieldAccess(
                Box::new(Expr::This),
                component.name.clone(), Default::default(),
            )))],
        }),
        span: span(node),
    });
    vec![field, accessor]
}

fn record_canonical_constructor_decl(
    record_name: &str,
    components: &[Param],
    node: Option<tree_sitter::Node>,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> ConstructorDecl {
    let mut body = node
        .and_then(|node| node.child_by_field_name("body"))
        .map(|body| parse_block_like(body, source, diagnostics))
        .unwrap_or_default();
    body.statements
        .extend(record_component_assignment_stmts(components));
    ConstructorDecl {
            original_type_context: None,
        name: record_name.to_string(),
        rust_name: None,
        type_params: node
            .map(|node| parse_type_parameter_names(node, source))
            .unwrap_or_default(),
        type_param_bounds: node
            .map(|node| parse_type_parameter_bounds(node, source))
            .unwrap_or_default(),
        params: components.to_vec(),
        throws: node
            .map(|node| parse_throws(node, source))
            .unwrap_or_default(),
        modifiers: node
            .map(|node| parse_modifiers(node, source))
            .unwrap_or_else(|| vec![Modifier::Public]),
        body: Some(body),
        span: node.map(span).unwrap_or_default(),
    }
}

fn record_component_assignment_stmts(components: &[Param]) -> Vec<Stmt> {
    components
        .iter()
        .map(|component| Stmt::Assign {
            target: Expr::FieldAccess(Box::new(Expr::This), component.name.clone(), Default::default()),
            value: Expr::Var(component.name.clone(), Default::default()),
        })
        .collect()
}

fn record_constructor_is_canonical(ctor: &ConstructorDecl, components: &[Param]) -> bool {
    ctor.params.len() == components.len()
        && ctor
            .params
            .iter()
            .zip(components)
            .all(|(param, component)| param.ty == component.ty)
}

fn parse_enum_member_node(
    node: tree_sitter::Node,
    enum_name: &str,
    source: &str,
    diagnostics: &mut DiagnosticBag,
    members: &mut Vec<Member>,
    static_init_blocks: &mut Vec<crate::java_ir::StaticInitBlock>,
) {
    match node.kind() {
        "enum_constant" => {
            if let Some(field) = parse_enum_constant_decl(&node, enum_name, source) {
                members.push(Member::Field(field));
            }
        }
        "field_declaration" => members.extend(parse_field_decl(node, source)),
        "constructor_declaration" => {
            members.push(Member::Constructor(parse_constructor_decl(
                node,
                source,
                diagnostics,
            )));
        }
        "method_declaration" => {
            members.push(Member::Method(parse_method_decl(node, source, diagnostics)));
        }
        "class_declaration" => {
            members.push(Member::Type(parse_class_decl(node, source, diagnostics)));
        }
        "interface_declaration" => {
            members.push(Member::Type(parse_interface_decl(
                node,
                source,
                diagnostics,
            )));
        }
        "enum_declaration" => {
            members.push(Member::Type(parse_enum_decl(node, source, diagnostics)));
        }
        "record_declaration" => {
            members.push(Member::Type(parse_record_decl(node, source, diagnostics)));
        }
        "annotation_type_declaration" => {
            members.push(Member::Type(parse_annotation_type_decl(
                node,
                source,
                diagnostics,
            )));
        }
        "static_initializer" => {
            static_init_blocks.push(crate::java_ir::StaticInitBlock {
                member_index: members.len(),
                block: parse_static_initializer_block(node, source, diagnostics),
            });
        }
        "enum_body_declarations" => {
            for child in named_children(node) {
                parse_enum_member_node(
                    child,
                    enum_name,
                    source,
                    diagnostics,
                    members,
                    static_init_blocks,
                );
            }
        }
        _ => {
            if let Some(member) = unsupported_member_for_node(node) {
                members.push(member);
            }
        }
    }
}

fn parse_enum_constant_decl(
    node: &tree_sitter::Node,
    enum_name: &str,
    source: &str,
) -> Option<FieldDecl> {
    let name = field_text(*node, "name", source)
        .or_else(|| first_named_child(*node).map(|child| text(child, source).to_string()))?;
    let args = node
        .child_by_field_name("arguments")
        .or_else(|| {
            named_children(*node)
                .into_iter()
                .find(|child| child.kind() == "argument_list")
        })
        .map(|args| parse_arg_list(args, source))
        .unwrap_or_default();
    let body = named_children(*node)
        .into_iter()
        .find(|child| child.kind() == "class_body")
        .map(|body| parse_anonymous_class_body(body, source));
    let initializer = Some(Expr::New { origin: Default::default(),
        infer_type_arguments: false,
        ty: JavaType::Named {
            name: enum_name.to_string(),
            args: Vec::new(),
        },
        qualifier: None,
        args,
        body,
        resolved: None,
    });
    Some(FieldDecl {
            original_type_use: None,
        name,
        ty: JavaType::Named {
            name: enum_name.to_string(),
            args: Vec::new(),
        },
        modifiers: vec![
            Modifier::Public,
            Modifier::Static,
            Modifier::Final,
            Modifier::EnumConstant,
        ],
        initializer,
        span: span(*node),
    })
}

fn parse_annotation_type_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> TypeDecl {
    let mut members = Vec::new();
    if let Some(body) = node.child_by_field_name("body") {
        for child in named_children(body) {
            match child.kind() {
                "constant_declaration" | "field_declaration" => {
                    members.extend(parse_field_decl(child, source));
                }
                "method_declaration" | "annotation_type_element_declaration" => {
                    members.push(Member::Method(parse_interface_method_decl(
                        child,
                        source,
                        diagnostics,
                    )));
                }
                _ => {
                    if let Some(member) = unsupported_member_for_node(child) {
                        members.push(member);
                    }
                }
            }
        }
    }

    TypeDecl {
        source_names: None,
        original_declaration: None,
            compiler_anonymous_origin: None,
        static_init_blocks: Vec::new(),
        kind: TypeKind::Interface,
        name: field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string()),
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        modifiers: parse_modifiers(node, source),
        extends: None,
        implements: Vec::new(),
        permits: Vec::new(),
        members,
        span: span(node),
    }
}

fn parse_field_decl(node: tree_sitter::Node, source: &str) -> Vec<Member> {
    let ty = node
        .child_by_field_name("type")
        .map(|node| parse_type_node(node, source))
        .unwrap_or_else(|| JavaType::Unknown("field".to_string()));
    let declaration_text = text(node, source);
    let mut modifiers = parse_modifiers(node, source);
    if node.kind() == "constant_declaration" {
        for implicit in [Modifier::Public, Modifier::Static, Modifier::Final] {
            if !modifiers.contains(&implicit) {
                modifiers.push(implicit);
            }
        }
    }
    let mut declarators = field_children(node, "declarator");
    if declarators.is_empty() {
        declarators = named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "variable_declarator")
            .collect();
    }
    declarators
        .into_iter()
        .filter_map(|decl| {
            let name = field_text(decl, "name", source)?;
            let initializer = decl
                .child_by_field_name("value")
                .map(|value| parse_expr_node(value, source));
            Some(Member::Field(FieldDecl {
            original_type_use: None,
                name: expression_identifier_name(&name),
                ty: type_with_declarator_array_dimensions(&ty, declaration_text, &name),
                modifiers: modifiers.clone(),
                initializer,
                span: span(decl),
            }))
        })
        .collect()
}

fn is_java_constant_name(name: &str) -> bool {
    name.chars()
        .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        && name.chars().any(|ch| ch.is_ascii_uppercase())
}

fn parse_constructor_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> ConstructorDecl {
    ConstructorDecl {
            original_type_context: None,
        name: field_text(node, "name", source).unwrap_or_else(|| "Unknown".to_string()),
        rust_name: None,
        type_params: parse_type_parameter_names(node, source),
        type_param_bounds: parse_type_parameter_bounds(node, source),
        params: node
            .child_by_field_name("parameters")
            .map(|params| parse_params_node(params, source))
            .unwrap_or_default(),
        throws: parse_throws(node, source),
        modifiers: parse_modifiers(node, source),
        body: node
            .child_by_field_name("body")
            .map(|body| parse_block_like(body, source, diagnostics)),
        span: span(node),
    }
}

fn parse_interface_method_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> MethodDecl {
    let mut method = parse_method_decl(node, source, diagnostics);
    if !method.modifiers.iter().any(|modifier| {
        matches!(
            modifier,
            Modifier::Public | Modifier::Protected | Modifier::Private
        )
    }) {
        method.modifiers.push(Modifier::Public);
    }
    if method.body.is_none() && !method.modifiers.contains(&Modifier::Abstract) {
        method.modifiers.push(Modifier::Abstract);
    }
    method
}

fn parse_method_decl(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> MethodDecl {
    MethodDecl {
            original_type_context: None,
        name: field_text(node, "name", source).unwrap_or_else(|| "unknown".to_string()),
        rust_name: None,
        type_params: parse_type_parameter_names(node, source),
        type_param_bounds: parse_type_parameter_bounds(node, source),
        return_type: node
            .child_by_field_name("type")
            .map(|node| parse_type_node(node, source))
            .unwrap_or(JavaType::Void),
        throws: parse_throws(node, source),
        params: node
            .child_by_field_name("parameters")
            .map(|params| parse_params_node(params, source))
            .unwrap_or_default(),
        modifiers: parse_modifiers(node, source),
        body: node
            .child_by_field_name("body")
            .map(|body| parse_block_like(body, source, diagnostics)),
        span: span(node),
    }
}

/// Exact original formal syntax shared by the parser and TYPE provenance.
/// A missing type node remains parseable where the legacy text fallback works,
/// but cannot manufacture an exact original TYPE-use receipt.
pub(crate) struct OriginalFormalParameterSyntax<'tree> {
    pub(crate) raw_name: String,
    pub(crate) type_node: Option<tree_sitter::Node<'tree>>,
    pub(crate) parameter: Param,
}
pub(crate) fn original_formal_parameter_syntax<'tree>(param: tree_sitter::Node<'tree>, source: &str) -> Option<OriginalFormalParameterSyntax<'tree>> {
    // Spread parameters keep their name under a variable declarator
    // in tree-sitter-java, unlike ordinary formal parameters.
    let name = field_text(param, "name", source).or_else(|| {
        named_children(param)
            .into_iter()
            .find(|child| child.kind() == "variable_declarator")
            .and_then(|declarator| field_text(declarator, "name", source))
    })?;
    let is_varargs =
        param.kind() == "spread_parameter" || text(param, source).contains("...");
    let type_node = param
        .child_by_field_name("type")
        .or_else(|| {
            if !is_varargs {
                return None;
            }
            named_children(param).into_iter().find(|child| {
                matches!(
                    child.kind(),
                    "type_identifier"
                        | "scoped_type_identifier"
                        | "generic_type"
                        | "array_type"
                        | "integral_type"
                        | "floating_point_type"
                        | "boolean_type"
                        | "annotated_type"
                )
            })
        });
    let ty = type_node
        .map(|node| {
            let mut ty = parse_type_node(node, source);
            if is_varargs {
                ty = JavaType::Array(Box::new(ty));
            }
            ty = type_with_declarator_array_dimensions(&ty, text(param, source), &name);
            ty
        })
        .or_else(|| {
            is_varargs
                .then(|| varargs_type_from_param_text(text(param, source)))
                .flatten()
        })
        .unwrap_or_else(|| JavaType::Unknown(name.clone()));
    Some(OriginalFormalParameterSyntax { raw_name: name.clone(), type_node, parameter: Param {
        name: to_snake_case(&name),
        source_name: expression_identifier_name(&name),
        ty,
        is_varargs,
        binding: None,
    } })
}

fn parse_params_node(node: tree_sitter::Node, source: &str) -> Vec<Param> {
    let params = named_children(node).into_iter()
        .filter(|child| matches!(child.kind(), "formal_parameter" | "spread_parameter"))
        .filter_map(|param| original_formal_parameter_syntax(param, source).map(|syntax| syntax.parameter))
        .collect::<Vec<_>>();
    if params.is_empty()
        || (text(node, source).contains("...") && !params.iter().any(|p| p.is_varargs))
    {
        let fallback = parse_params_text_fallback(text(node, source));
        if fallback.len() > params.len() {
            fallback
        } else {
            params
        }
    } else {
        params
    }
}

fn parse_params_text_fallback(params_text: &str) -> Vec<Param> {
    let params_text = params_text
        .trim()
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .unwrap_or(params_text)
        .trim();
    if params_text.is_empty() {
        return Vec::new();
    }

    split_top_level_commas(params_text)
        .into_iter()
        .filter_map(parse_param_text_fallback)
        .collect()
}

fn parse_param_text_fallback(param_text: &str) -> Option<Param> {
    let mut param_text = param_text.trim();
    while let Some(rest) = param_text.strip_prefix("final ") {
        param_text = rest.trim_start();
    }
    let (type_text, name) = param_text.rsplit_once(char::is_whitespace)?;
    let mut name = name.trim();
    let mut declarator_array_depth = 0usize;
    while let Some(rest) = name.strip_suffix("[]") {
        declarator_array_depth += 1;
        name = rest.trim_end();
    }
    let is_varargs = type_text.contains("...");
    let mut ty = if is_varargs {
        varargs_type_from_param_text(type_text)?
    } else {
        parse_type_text(type_text)
    };
    for _ in 0..declarator_array_depth.saturating_sub(java_array_depth(&ty)) {
        ty = JavaType::Array(Box::new(ty));
    }
    Some(Param {
        name: to_snake_case(name),
        source_name: expression_identifier_name(name),
        ty,
        is_varargs,
        binding: None,
    })
}

fn varargs_type_from_param_text(param_text: &str) -> Option<JavaType> {
    let type_text = param_text.split("...").next()?.trim();
    (!type_text.is_empty()).then(|| JavaType::Array(Box::new(parse_type_text(type_text))))
}

fn parse_throws(node: tree_sitter::Node, source: &str) -> Vec<JavaType> {
    named_children(node)
        .into_iter()
        .find(|child| child.kind() == "throws")
        .map(|throws| {
            text(throws, source)
                .trim()
                .trim_start_matches("throws")
                .split(',')
                .filter_map(|part| {
                    let part = part.trim();
                    if part.is_empty() {
                        None
                    } else {
                        Some(parse_type(part))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A `static_initializer` node wraps a single `block`; lower that block's
/// statements. Falls back to the node itself so a malformed tree still yields
/// whatever statements are present rather than silently dropping them.
fn parse_static_initializer_block(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Block {
    let block = named_children(node)
        .into_iter()
        .find(|child| child.kind() == "block")
        .unwrap_or(node);
    parse_block_like(block, source, diagnostics)
}

fn parse_block_like(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Block {
    let mut statements = Vec::new();
    for child in named_children(node) {
        match child.kind() {
            "line_comment" | "block_comment" => {}
            kind if is_empty_statement_kind(kind) => {}
            "statement" => {
                if let Some(stmt) = first_named_child(child) {
                    if !matches!(stmt.kind(), "line_comment" | "block_comment")
                        && !is_empty_statement_kind(stmt.kind())
                    {
                        statements.extend(parse_stmt_nodes(stmt, source, diagnostics));
                    }
                }
            }
            "local_variable_declaration"
            | "expression_statement"
            | "return_statement"
            | "if_statement"
            | "while_statement"
            | "do_statement"
            | "for_statement"
            | "enhanced_for_statement"
            | "try_statement"
            | "try_with_resources_statement"
            | "synchronized_statement"
            | "throw_statement"
            | "assert_statement"
            | "switch_expression"
            | "switch_statement"
            | "break_statement"
            | "continue_statement"
            | "labeled_statement"
            | "block"
            | "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
            | "explicit_constructor_invocation" => {
                statements.extend(parse_stmt_nodes(child, source, diagnostics));
            }
            _ if child.is_named() => statements.push(Stmt::Unsupported(format!(
                "unsupported statement node: {}",
                child.kind()
            ))),
            _ => {}
        }
    }
    Block { statements }
}

fn parse_stmt_nodes(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Vec<Stmt> {
    match node.kind() {
        "line_comment" | "block_comment" => Vec::new(),
        "local_variable_declaration" => parse_local_var_decls(node, source),
        _ => vec![parse_stmt_node(node, source, diagnostics)],
    }
}

fn parse_stmt_node(node: tree_sitter::Node, source: &str, diagnostics: &mut DiagnosticBag) -> Stmt {
    match node.kind() {
        "line_comment" | "block_comment" => Stmt::Block(Block::default()),
        kind if is_empty_statement_kind(kind) => Stmt::Block(Block::default()),
        "block" => Stmt::Block(parse_block_like(node, source, diagnostics)),
        "local_variable_declaration" => parse_local_var_decl(node, source),
        "expression_statement" => first_named_child(node)
            .map(|expr| parse_expr_statement(expr, source))
            .unwrap_or_else(|| Stmt::Unsupported("empty expression statement".to_string())),
        "return_statement" => first_named_child(node)
            .map(|expr| Stmt::Return(Some(parse_expr_node(expr, source))))
            .unwrap_or(Stmt::Return(None)),
        "if_statement" => parse_if_node(node, source, diagnostics),
        "while_statement" => parse_while_node(node, source, diagnostics),
        "do_statement" => parse_do_while_node(node, source, diagnostics),
        "for_statement" => parse_for_node(node, source, diagnostics),
        "enhanced_for_statement" => parse_enhanced_for_node(node, source, diagnostics),
        "labeled_statement" => parse_labeled_node(node, source, diagnostics),
        "break_statement" => {
            Stmt::Break(first_named_child(node).map(|id| parse_label_ident(id, source)))
        }
        "continue_statement" => {
            Stmt::Continue(first_named_child(node).map(|id| parse_label_ident(id, source)))
        }
        "try_statement" | "try_with_resources_statement" => {
            parse_try_node(node, source, diagnostics)
        }
        "synchronized_statement" => parse_synchronized_node(node, source, diagnostics),
        "throw_statement" => first_named_child(node)
            .map(|expr| Stmt::Throw(parse_expr_node(expr, source)))
            .unwrap_or_else(|| Stmt::Unsupported("throw without expression".to_string())),
        "assert_statement" => parse_assert_node(node, source),
        "switch_expression" | "switch_block" | "switch_statement" => {
            parse_switch_node(node, source, diagnostics)
        }
        "class_declaration" => Stmt::LocalType(parse_class_decl(node, source, diagnostics)),
        "interface_declaration" => Stmt::LocalType(parse_interface_decl(node, source, diagnostics)),
        "enum_declaration" => Stmt::LocalType(parse_enum_decl(node, source, diagnostics)),
        "record_declaration" => Stmt::LocalType(parse_record_decl(node, source, diagnostics)),
        "annotation_type_declaration" => {
            Stmt::LocalType(parse_annotation_type_decl(node, source, diagnostics))
        }
        "explicit_constructor_invocation" => {
            parse_constructor_invocation(node, source, diagnostics)
        }
        _ => Stmt::Unsupported(format!("unsupported statement node: {}", node.kind())),
    }
}

fn parse_label_ident(node: tree_sitter::Node, source: &str) -> String {
    to_snake_case(text(node, source))
}

fn parse_assert_node(node: tree_sitter::Node, source: &str) -> Stmt {
    let mut exprs = named_children(node)
        .into_iter()
        .filter(|child| child.kind() != "comment")
        .map(|child| parse_expr_node(child, source));
    let Some(condition) = exprs.next() else {
        return Stmt::Unsupported("assert without condition".to_string());
    };
    let message = exprs.next();
    Stmt::If {
        condition: Expr::Unary {
            op: UnaryOp::Not,
            expr: Box::new(condition),
        },
        then_block: Block {
            statements: vec![Stmt::Throw(Expr::New { origin: Default::default(),
                infer_type_arguments: false,
                ty: JavaType::Named {
                    name: "AssertionError".to_string(),
                    args: Vec::new(),
                },
                qualifier: None,
                args: message.into_iter().collect(),
                body: None,
                resolved: None,
            })],
        },
        else_block: None,
    }
}

fn parse_labeled_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    let label = node
        .child_by_field_name("label")
        .or_else(|| {
            named_children(node)
                .into_iter()
                .find(|child| child.kind() == "identifier")
        })
        .map(|label| parse_label_ident(label, source))
        .unwrap_or_else(|| "label".to_string());
    let body = node.child_by_field_name("body").or_else(|| {
        named_children(node)
            .into_iter()
            .find(|child| child.kind() != "identifier")
    });
    let Some(body) = body else {
        return Stmt::Unsupported(format!(
            "labeled statement without body: {}",
            text(node, source)
        ));
    };
    attach_label_to_stmt(label, parse_stmt_node(body, source, diagnostics))
}

fn attach_label_to_stmt(label: String, stmt: Stmt) -> Stmt {
    match stmt {
        Stmt::While {
            condition, body, ..
        } => Stmt::While {
            condition,
            body,
            label: Some(label),
        },
        Stmt::DoWhile {
            body, condition, ..
        } => Stmt::DoWhile {
            body,
            condition,
            label: Some(label),
        },
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => Stmt::For {
            init,
            condition,
            update,
            body,
            label: Some(label),
        },
        Stmt::EnhancedFor {
            origin,
            var_type,
            var_name,
            source_var_name,
            iterable,
            body,
            binding,
            ..
        } => Stmt::EnhancedFor {
            origin,
            var_type,
            var_name,
            source_var_name,
            iterable,
            body,
            label: Some(label),
            binding,
        },
        Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => Stmt::LabeledBlock { label, body },
        other => Stmt::LabeledBlock {
            label,
            body: Block {
                statements: vec![other],
            },
        },
    }
}

fn parse_synchronized_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    let monitor = named_children(node)
        .into_iter()
        .find(|child| child.kind() != "block")
        .map(|object| parse_expr_node(object, source));
    let body = node
        .child_by_field_name("body")
        .map(|body| parse_block_like(body, source, diagnostics))
        .unwrap_or_default();
    if matches!(monitor, Some(Expr::This)) {
        // Synchronized-this blocks use the same object-owned monitor as
        // synchronized instance methods.  Preserve the lexical boundary in
        // the existing block IR with an internal, unrepresentable Java label;
        // lowering consumes it before ordinary label handling.
        Stmt::LabeledBlock {
            label: "__java_synchronized_this".to_string(),
            body,
        }
    } else if let Some(monitor) = monitor {
        crate::java_ir::synchronized_monitor_block(monitor, body)
    } else {
        Stmt::Unsupported("synchronized statement without a monitor operand".to_string())
    }
}

fn parse_try_node(node: tree_sitter::Node, source: &str, diagnostics: &mut DiagnosticBag) -> Stmt {
    let body = node
        .child_by_field_name("body")
        .map(|body| parse_block_like(body, source, diagnostics))
        .unwrap_or_default();
    let resources = node
        .child_by_field_name("resources")
        .map(|resources| parse_try_resources(resources, source))
        .unwrap_or_default();
    let catches = named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "catch_clause")
        .map(|catch| parse_catch_clause(catch, source, diagnostics))
        .collect();
    let finally_block = named_children(node)
        .into_iter()
        .find(|child| child.kind() == "finally_clause")
        .and_then(|finally_clause| {
            named_children(finally_clause)
                .into_iter()
                .find(|child| child.kind() == "block")
        })
        .map(|block| parse_block_like(block, source, diagnostics));
    Stmt::Try {
        resources,
        body,
        catches,
        finally_block,
    }
}

fn parse_try_resources(node: tree_sitter::Node, source: &str) -> Vec<Stmt> {
    named_children(node)
        .into_iter()
        .flat_map(|child| match child.kind() {
            "local_variable_declaration" => parse_local_var_decls(child, source),
            "resource" => parse_resource_node(child, source),
            "identifier" | "field_access" => vec![Stmt::Expr(parse_expr_node(child, source))],
            _ => Vec::new(),
        })
        .collect()
}

fn parse_resource_node(node: tree_sitter::Node, source: &str) -> Vec<Stmt> {
    if let Some(stmt) = parse_resource_declaration_text(text(node, source)) {
        return vec![stmt];
    }
    named_children(node)
        .into_iter()
        .flat_map(|child| match child.kind() {
            "local_variable_declaration" => parse_local_var_decls(child, source),
            "identifier" | "field_access" => vec![Stmt::Expr(parse_expr_node(child, source))],
            _ => Vec::new(),
        })
        .collect()
}

fn parse_resource_declaration_text(src: &str) -> Option<Stmt> {
    let (left, right) = src.split_once('=')?;
    let left = left.trim();
    let (ty, name) = left.rsplit_once(char::is_whitespace)?;
    Some(Stmt::VarDecl {
                original_span: Default::default(),
        ty: parse_type(ty.trim()),
        name: to_snake_case(name.trim()),
        source_name: expression_identifier_name(name.trim()),
        initializer: Some(parse_expr(right.trim())),
        binding: None,
        is_final: true,
    })
}

fn parse_catch_clause(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> CatchClause {
    let parameter = named_children(node)
        .into_iter()
        .find(|child| child.kind() == "catch_formal_parameter");
    let types = parameter
        .and_then(|param| {
            named_children(param)
                .into_iter()
                .find(|child| child.kind() == "catch_type")
        })
        .map(|catch_type| {
            text(catch_type, source)
                .split('|')
                .map(|part| parse_type(part.trim()))
                .collect()
        })
        .unwrap_or_default();
    let (name, source_name) = parameter
        .and_then(|param| field_text(param, "name", source))
        .map(|name| (to_snake_case(&name), expression_identifier_name(&name)))
        .unwrap_or_else(|| ("ex".to_string(), "ex".to_string()));
    let body = node
        .child_by_field_name("body")
        .map(|body| parse_block_like(body, source, diagnostics))
        .unwrap_or_default();
    CatchClause {
        origin: if CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get) {crate::original_java_authority::CatchClauseOrigin::parsed(span(node))} else {Default::default()},
        types,
        name,
        source_name,
        body,
        binding: None,
    }
}

fn parse_switch_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    let selector = node
        .child_by_field_name("condition")
        .map(|condition| parse_condition_node(condition, source))
        .unwrap_or_else(|| unsupported_expr_node(node, "switch without selector"));
    let cases = node
        .child_by_field_name("body")
        .map(|body| parse_switch_block(body, source, diagnostics))
        .unwrap_or_default();
    Stmt::Switch { selector, cases }
}

fn parse_switch_block(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Vec<SwitchCase> {
    named_children(node)
        .into_iter()
        .filter_map(|child| match child.kind() {
            "switch_block_statement_group" => Some(parse_switch_group(child, source, diagnostics)),
            "switch_rule" => Some(parse_switch_rule_case(child, source, diagnostics)),
            _ => None,
        })
        .collect()
}

fn parse_switch_group(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> SwitchCase {
    let mut labels = Vec::new();
    let mut statements = Vec::new();
    for child in named_children(node) {
        match child.kind() {
            "switch_label" => labels.extend(parse_switch_labels(child, source)),
            "line_comment" | "block_comment" => {}
            "statement" => {
                if let Some(stmt) = first_named_child(child) {
                    if !is_empty_statement_kind(stmt.kind()) {
                        statements.extend(parse_stmt_nodes(stmt, source, diagnostics));
                    }
                }
            }
            _ => statements.extend(parse_stmt_nodes(child, source, diagnostics)),
        }
    }
    SwitchCase { labels, statements }
}

fn parse_switch_rule_case(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> SwitchCase {
    let mut labels = Vec::new();
    let mut statements = Vec::new();
    for child in named_children(node) {
        match child.kind() {
            "switch_label" => labels.extend(parse_switch_labels(child, source)),
            "line_comment" | "block_comment" => {}
            "expression_statement" | "throw_statement" | "block" => {
                statements.extend(parse_stmt_nodes(child, source, diagnostics));
            }
            _ => statements.extend(parse_stmt_nodes(child, source, diagnostics)),
        }
    }
    if !statements
        .last()
        .is_some_and(|stmt| matches!(stmt, Stmt::Break(_) | Stmt::Return(_) | Stmt::Throw(_)))
    {
        statements.push(Stmt::Break(None));
    }
    SwitchCase { labels, statements }
}

fn parse_switch_labels(node: tree_sitter::Node, source: &str) -> Vec<SwitchLabel> {
    let labels = named_children(node)
        .into_iter()
        .filter(|label| !matches!(label.kind(), "line_comment" | "block_comment" | "guard"))
        .map(|label| SwitchLabel::Expr(parse_expr_node(label, source)))
        .collect::<Vec<_>>();
    if labels.is_empty() {
        vec![SwitchLabel::Default]
    } else {
        labels
    }
}

fn parse_constructor_invocation(
    node: tree_sitter::Node,
    source: &str,
    _diagnostics: &mut DiagnosticBag,
) -> Stmt {
    let kind = match node.child_by_field_name("constructor") {
        Some(constructor) if constructor.kind() == "super" => ConstructorInvocationKind::Super,
        _ => ConstructorInvocationKind::This,
    };
    Stmt::ConstructorInvocation {
        kind,
        args: node
            .child_by_field_name("arguments")
            .map(|args| parse_arg_list(args, source))
            .unwrap_or_default(),
        resolved: None,
    }
}

fn parse_expr_statement(node: tree_sitter::Node, source: &str) -> Stmt {
    if node.kind() == "assignment_expression" {
        let target = node
            .child_by_field_name("left")
            .map(|n| parse_expr_node(n, source));
        let value = node
            .child_by_field_name("right")
            .map(|n| parse_expr_node(n, source));
        let op = node
            .child_by_field_name("operator")
            .map(|n| text(n, source));
        if let (Some(target), Some(value)) = (target, value) {
            if let Some(operation)=parse_compound_assignment_op(op) {
                return Stmt::Expr(Expr::Binary {op:BinaryOp::CompoundAssign(operation),left:Box::new(target),right:Box::new(value)});
            }
            return Stmt::Assign { target, value };
        }
    }
    Stmt::Expr(parse_expr_node(node, source))
}

fn parse_local_var_decl(node: tree_sitter::Node, source: &str) -> Stmt {
    parse_local_var_decls(node, source)
        .into_iter()
        .next()
        .unwrap_or_else(|| Stmt::Unsupported("local variable without declarator".to_string()))
}

fn parse_local_var_decls(node: tree_sitter::Node, source: &str) -> Vec<Stmt> {
    let ty = node
        .child_by_field_name("type")
        .map(|node| parse_type_node(node, source))
        .unwrap_or_else(|| JavaType::Unknown("local".to_string()));
    let declaration_text = text(node, source);
    let declarators = field_children(node, "declarator");
    if declarators.is_empty() {
        return vec![Stmt::Unsupported(
            "local variable without declarator".to_string(),
        )];
    }
    declarators
        .into_iter()
        .map(|declarator| {
            let name =
                field_text(declarator, "name", source).unwrap_or_else(|| "unknown".to_string());
            let initializer = declarator
                .child_by_field_name("value")
                .map(|value| parse_expr_node(value, source));
            Stmt::VarDecl {
                original_span: span(declarator),
                ty: type_with_declarator_array_dimensions(&ty, declaration_text, &name),
                name: to_snake_case(&name),
                source_name: expression_identifier_name(&name),
                initializer,
                binding: None,
                is_final: parse_modifiers(node, source).contains(&Modifier::Final),
            }
        })
        .collect()
}

fn type_with_declarator_array_dimensions(
    base_ty: &JavaType,
    declaration_text: &str,
    name: &str,
) -> JavaType {
    let declarator_depth = local_declarator_array_depth(declaration_text, name);
    (0..declarator_depth).fold(base_ty.clone(), |ty, _| JavaType::Array(Box::new(ty)))
}

fn local_declarator_array_depth(declaration_text: &str, name: &str) -> usize {
    let Some(name_start) = find_identifier_occurrence(declaration_text, name) else {
        return 0;
    };
    let suffix = &declaration_text[name_start + name.len()..];
    // The parser's `type` field already contains dimensions written with the
    // base type (`File[] a`).  Only dimensions attached to this particular
    // declarator belong here (`File a[]`).  Counting every `[]` before `name`
    // also counts earlier declarators in declarations such as
    // `File inputs[], outputs[]`, incorrectly making `outputs` two-dimensional.
    count_immediate_empty_array_suffixes(suffix)
}

fn find_identifier_occurrence(haystack: &str, ident: &str) -> Option<usize> {
    haystack.match_indices(ident).find_map(|(index, _)| {
        let before = haystack[..index].chars().next_back();
        let after = haystack[index + ident.len()..].chars().next();
        let before_boundary = before.is_none_or(|ch| !(ch == '_' || ch.is_ascii_alphanumeric()));
        let after_boundary = after.is_none_or(|ch| !(ch == '_' || ch.is_ascii_alphanumeric()));
        (before_boundary && after_boundary).then_some(index)
    })
}

fn count_immediate_empty_array_suffixes(mut text: &str) -> usize {
    let mut depth = 0;
    loop {
        text = text.trim_start();
        let Some(rest) = text.strip_prefix("[]") else {
            return depth;
        };
        depth += 1;
        text = rest;
    }
}

fn java_array_depth(ty: &JavaType) -> usize {
    match ty {
        JavaType::Array(inner) => 1 + java_array_depth(inner),
        _ => 0,
    }
}

fn parse_if_node(node: tree_sitter::Node, source: &str, diagnostics: &mut DiagnosticBag) -> Stmt {
    Stmt::If {
        condition: node
            .child_by_field_name("condition")
            .map(|condition| parse_condition_node(condition, source))
            .unwrap_or_else(|| unsupported_expr_node(node, "if_statement without condition")),
        then_block: node
            .child_by_field_name("consequence")
            .map(|stmt| statement_as_block(stmt, source, diagnostics))
            .unwrap_or_default(),
        else_block: node
            .child_by_field_name("alternative")
            .map(|stmt| statement_as_block(stmt, source, diagnostics)),
    }
}

fn parse_while_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    Stmt::While {
        condition: node
            .child_by_field_name("condition")
            .map(|condition| parse_condition_node(condition, source))
            .unwrap_or_else(|| unsupported_expr_node(node, "while_statement without condition")),
        body: node
            .child_by_field_name("body")
            .map(|stmt| statement_as_block(stmt, source, diagnostics))
            .unwrap_or_default(),
        label: None,
    }
}

fn parse_do_while_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    Stmt::DoWhile {
        body: node
            .child_by_field_name("body")
            .map(|stmt| statement_as_block(stmt, source, diagnostics))
            .unwrap_or_default(),
        condition: node
            .child_by_field_name("condition")
            .map(|condition| parse_condition_node(condition, source))
            .unwrap_or_else(|| unsupported_expr_node(node, "do_statement without condition")),
        label: None,
    }
}

fn parse_for_node(node: tree_sitter::Node, source: &str, diagnostics: &mut DiagnosticBag) -> Stmt {
    let init = field_children(node, "init")
        .into_iter()
        .flat_map(|init| {
            if init.kind() == "local_variable_declaration" {
                parse_local_var_decls(init, source)
            } else {
                vec![Stmt::Expr(parse_expr_node(init, source))]
            }
        })
        .collect();
    let update = field_children(node, "update")
        .into_iter()
        .map(|update| parse_expr_node(update, source))
        .collect();
    Stmt::For {
        init,
        condition: node
            .child_by_field_name("condition")
            .map(|condition| parse_expr_node(condition, source)),
        update,
        body: node
            .child_by_field_name("body")
            .map(|stmt| statement_as_block(stmt, source, diagnostics))
            .unwrap_or_default(),
        label: None,
    }
}

fn parse_enhanced_for_node(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Stmt {
    let raw_name = node
        .child_by_field_name("name")
        .map(|node| text(node, source).to_string());
    let var_name = raw_name
        .as_deref()
        .map(to_snake_case)
        .unwrap_or_else(|| "item".to_string());
    let source_var_name = raw_name
        .as_deref()
        .map(expression_identifier_name)
        .unwrap_or_else(|| "item".to_string());
    let base_var_type = node
        .child_by_field_name("type")
        .map(|node| parse_type_node(node, source))
        .unwrap_or_else(|| JavaType::Unknown("enhanced_for".to_string()));
    let var_type = raw_name
        .as_deref()
        .map(|name| type_with_declarator_array_dimensions(&base_var_type, text(node, source), name))
        .unwrap_or(base_var_type);
    Stmt::EnhancedFor {
        origin: parsed_enhanced_for_origin(span(node)),
        var_type,
        var_name,
        source_var_name,
        iterable: node
            .child_by_field_name("value")
            .map(|node| parse_expr_node(node, source))
            .unwrap_or_else(|| {
                unsupported_expr_node(node, "enhanced_for_statement without iterable")
            }),
        body: node
            .child_by_field_name("body")
            .map(|stmt| statement_as_block(stmt, source, diagnostics))
            .unwrap_or_default(),
        label: None,
        binding: None,
    }
}

fn statement_as_block(
    node: tree_sitter::Node,
    source: &str,
    diagnostics: &mut DiagnosticBag,
) -> Block {
    if node.kind() == "block" {
        parse_block_like(node, source, diagnostics)
    } else if node.kind() == "statement" {
        first_named_child(node)
            .filter(|stmt| !is_empty_statement_kind(stmt.kind()))
            .map(|stmt| Block {
                statements: parse_stmt_nodes(stmt, source, diagnostics),
            })
            .unwrap_or_default()
    } else if is_empty_statement_kind(node.kind()) {
        Block::default()
    } else {
        Block {
            statements: parse_stmt_nodes(node, source, diagnostics),
        }
    }
}

fn is_empty_statement_kind(kind: &str) -> bool {
    matches!(kind, ";" | "empty_statement")
}

fn parse_condition_node(node: tree_sitter::Node, source: &str) -> Expr {
    if node.kind() == "parenthesized_expression" {
        first_named_non_comment_child(node)
            .map(|child| parse_expr_node(child, source))
            .unwrap_or_else(|| unsupported_expr_node(node, "empty parenthesized condition"))
    } else {
        parse_expr_node(node, source)
    }
}

fn parse_expr_node(node: tree_sitter::Node, source: &str) -> Expr {
    match node.kind() {
        "parenthesized_expression" => first_named_non_comment_child(node)
            .map(|child| parse_expr_node(child, source))
            .unwrap_or_else(|| unsupported_expr_node(node, "empty parenthesized expression")),
        "identifier" => Expr::Var(expression_identifier_name(text(node, source)), parsed_value_origin(span(node), false)),
        "this" => Expr::This,
        "super" => Expr::Super,
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal" => parse_integer_literal(text(node, source)),
        "decimal_floating_point_literal" => parse_decimal_floating_literal(text(node, source)),
        "hex_floating_point_literal" => parse_hex_floating_literal(text(node, source)),
        "true" => Expr::Literal(Literal::Bool(true)),
        "false" => Expr::Literal(Literal::Bool(false)),
        "null_literal" => Expr::Literal(Literal::Null),
        "string_literal" | "character_literal" => crate::java_literal::decode(text(node, source))
            .map(Expr::Literal)
            .unwrap_or_else(|reason| unsupported_expr_reason(reason.to_string())),
        "field_access" => {
            let object = node.child_by_field_name("object").map(|n| {
                if n.kind() == "identifier" {
                    let ident = text(n, source);
                    if ident
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_ascii_uppercase())
                    {
                        return Expr::Var(ident.to_string(), parsed_value_origin(span(n), false));
                    }
                }
                parse_expr_node(n, source)
            });
            let field = field_text(node, "field", source).unwrap_or_else(|| "unknown".to_string());
            if let Some(object) = object {
                Expr::FieldAccess(Box::new(object), field, parsed_value_origin(span(node), true))
            } else {
                Expr::Var(expression_identifier_name(&field), Default::default())
            }
        }
        "array_access" => {
            let mut children = named_children(node).into_iter();
            let array = children
                .next()
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| unsupported_expr_node(node, "array_access without array"));
            let index = children
                .next()
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| unsupported_expr_node(node, "array_access without index"));
            Expr::ArrayAccess(Box::new(array), Box::new(index))
        }
        "array_creation_expression" => parse_array_creation_expr(node, source),
        "array_initializer" => {
            Expr::ArrayInitializer(parse_array_initializer_elements(node, source))
        }
        "binary_expression" => {
            let left = node
                .child_by_field_name("left")
                .map(|n| parse_expr_node(n, source));
            let right = node
                .child_by_field_name("right")
                .map(|n| parse_expr_node(n, source));
            let op = node
                .child_by_field_name("operator")
                .and_then(|op| parse_binary_op(text(op, source)));
            match (left, op, right) {
                (Some(left), Some(op), Some(right)) => Expr::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                _ => unsupported_expr_node(node, "malformed binary_expression"),
            }
        }
        "assignment_expression" => {
            let left = node
                .child_by_field_name("left")
                .map(|n| parse_expr_node(n, source));
            let right = node
                .child_by_field_name("right")
                .map(|n| parse_expr_node(n, source));
            let op = node
                .child_by_field_name("operator")
                .map(|op| text(op, source));
            match (left, right) {
                (Some(left), Some(right)) => Expr::Binary {
                    op: parse_compound_assignment_op(op).map(BinaryOp::CompoundAssign).unwrap_or(BinaryOp::Assign),
                    left: Box::new(left),
                    right: Box::new(right),
                },
                _ => unsupported_expr_node(node, "malformed assignment_expression"),
            }
        }
        "update_expression" => parse_update_expr_node(node, source),
        "unary_expression" => {
            let operand = first_named_child(node);
            let raw = text(node, source).trim_start();
            let op = if raw.starts_with('!') {
                UnaryOp::Not
            } else if raw.starts_with('~') {
                UnaryOp::BitNot
            } else if raw.starts_with('-') {
                UnaryOp::Neg
            } else if raw.starts_with('+') {
                UnaryOp::Pos
            } else {
                return unsupported_expr_node(node, "unsupported unary_expression operator");
            };
            if op == UnaryOp::Neg
                && let Some(operand) = operand
                && operand.kind() == "decimal_integer_literal"
            {
                // JLS decimal boundary magnitudes are legal only as the
                // direct operand of unary minus. Keep ordinary positive and
                // parenthesized out-of-range literals invalid.
                let digits = text(operand, source).replace('_', "");
                match digits.as_str() {
                    "2147483648" => return Expr::Literal(Literal::Int(i32::MIN)),
                    "9223372036854775808L" | "9223372036854775808l" => {
                        return Expr::Literal(Literal::Long(i64::MIN));
                    }
                    _ => {}
                }
            }
            let expr = operand
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| unsupported_expr_node(node, "unary_expression without operand"));
            Expr::Unary {
                op,
                expr: Box::new(expr),
            }
        }
        "ternary_expression" => {
            let condition = node
                .child_by_field_name("condition")
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| {
                    unsupported_expr_node(node, "ternary_expression without condition")
                });
            let then_expr = node
                .child_by_field_name("consequence")
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| {
                    unsupported_expr_node(node, "ternary_expression without then branch")
                });
            let else_expr = node
                .child_by_field_name("alternative")
                .map(|node| parse_expr_node(node, source))
                .unwrap_or_else(|| {
                    unsupported_expr_node(node, "ternary_expression without else branch")
                });
            Expr::Ternary {
                origin: parsed_conditional_origin(span(node)),
                condition: Box::new(condition),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            }
        }
        "switch_expression" => parse_switch_expr_node(node, source),
        "method_invocation" => {
            let receiver = node.child_by_field_name("object").map(|object| {
                let receiver = interface_super_method_owner_expr(node, source)
                    .unwrap_or_else(|| parse_expr_node(object, source));
                Box::new(receiver)
            });
            Expr::Call {
                origin: crate::original_java_authority::CallExprOrigin::parsed(span(node)),
                type_args: named_children(node)
                    .into_iter()
                    .find(|child| child.kind() == "type_arguments")
                    .map(|args| parse_type_arguments_node(args, source))
                    .unwrap_or_default(),
                receiver,
                name: field_text(node, "name", source).unwrap_or_else(|| "unknown".to_string()),
                args: node
                    .child_by_field_name("arguments")
                    .map(|args| parse_arg_list(args, source))
                    .unwrap_or_default(),
                resolved: None,
            }
        }
        "object_creation_expression" => {
            let ty = parse_object_creation_type_node(node, source)
                .unwrap_or_else(|| JavaType::Unknown("new".to_string()));
            let qualifier = parse_object_creation_qualifier_node(node, source).map(Box::new);
            Expr::New { origin: crate::original_java_authority::NewExprOrigin::parsed(span(node), ty.clone()),
                ty,
                infer_type_arguments: node.child_by_field_name("type").is_some_and(|ty| {
                    named_children(ty).into_iter().any(|child| {
                        child.kind() == "type_arguments" && named_children(child).is_empty()
                    })
                }),
                qualifier,
                args: node
                    .child_by_field_name("arguments")
                    .map(|args| parse_arg_list(args, source))
                    .unwrap_or_default(),
                body: named_children(node)
                    .into_iter()
                    .find(|child| child.kind() == "class_body")
                    .map(|body| parse_anonymous_class_body(body, source)),
                resolved: None,
            }
        }
        "cast_expression" => Expr::Cast {
            origin: parsed_type_operation_origin(span(node), crate::original_java_authority::TypeOperationKind::Cast),
            ty: parse_cast_type_node(node, source),
            expr: Box::new(
                node.child_by_field_name("value")
                    .map(|value| parse_expr_node(value, source))
                    .unwrap_or_else(|| {
                        unsupported_expr_node(node, "cast_expression without value")
                    }),
            ),
        },
        "instanceof_expression" => parse_instanceof_expr_node(node, source),
        "lambda_expression" => parse_lambda_node(node, source),
        "method_reference" => parse_method_reference_node(node, source),
        "class_literal" => Expr::ClassLiteral(parse_class_literal_type_node(node, source), parsed_class_literal_origin(span(node))),
        _ => unsupported_expr_node(
            node,
            &format!("unsupported expression node: {}", node.kind()),
        ),
    }
}

/// Preserve constant and type-like identifiers until lexical resolution.
///
/// Rust-style normalization is intentionally delayed for this population:
/// eagerly mapping `X` to `x` makes it impossible to distinguish a static
/// constant `X` from an instance field `x`. Lowering already assigns Rust
/// names after it knows which declaration won. `Bounds` and a field `bounds`
/// likewise occupy distinct Java spellings even though Rust normalization
/// would merge them. This preserves spelling, not a decision that the name is
/// a type: an exact local binding still takes precedence during resolution.
pub(crate) fn expression_identifier_name(source_name: &str) -> String {
    if is_java_constant_name(source_name)
        || crate::java_naming::java_name_part_looks_like_type(source_name)
    {
        source_name.to_string()
    } else {
        to_snake_case_unescaped(source_name)
    }
}

fn interface_super_method_owner_expr(node: tree_sitter::Node, source: &str) -> Option<Expr> {
    let rendered = text(node, source);
    let owner = rendered.split_once(".super.")?.0.trim();
    if owner.is_empty() {
        return None;
    }
    Some(Expr::FieldAccess(
        Box::new(parse_static_owner_expr_text(owner)),
        "super".to_string(), Default::default(),
    ))
}

fn parse_static_owner_expr_text(owner: &str) -> Expr {
    owner
        .split('.')
        .filter(|segment| !segment.is_empty())
        .fold(None, |expr, segment| {
            let segment = if expr.is_none()
                && segment
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_uppercase())
            {
                segment.to_string()
            } else {
                to_snake_case_unescaped(segment)
            };
            Some(match expr {
                Some(expr) => Expr::FieldAccess(Box::new(expr), segment, Default::default()),
                None => Expr::Var(segment, Default::default()),
            })
        })
        .unwrap_or_else(|| Expr::Var(to_snake_case_unescaped(owner), Default::default()))
}

fn unsupported_expr_node(node: tree_sitter::Node, reason: &str) -> Expr {
    Expr::Unsupported {
        reason: reason.to_string(),
        span: span(node),
    }
}

fn unsupported_expr_reason(reason: impl Into<String>) -> Expr {
    Expr::Unsupported {
        reason: reason.into(),
        span: Span::default(),
    }
}

fn parse_switch_expr_node(node: tree_sitter::Node, source: &str) -> Expr {
    let selector = node
        .child_by_field_name("condition")
        .map(|condition| parse_condition_node(condition, source))
        .unwrap_or_else(|| unsupported_expr_node(node, "switch_expression without selector"));
    let cases = node
        .child_by_field_name("body")
        .map(|body| parse_switch_expr_block(body, source))
        .unwrap_or_default();
    Expr::Switch {
        selector: Box::new(selector),
        cases,
    }
}

fn parse_switch_expr_block(node: tree_sitter::Node, source: &str) -> Vec<SwitchExprCase> {
    let mut cases = Vec::new();
    let mut pending_labels = Vec::new();
    for child in named_children(node) {
        match child.kind() {
            "switch_rule" => {
                if !pending_labels.is_empty() {
                    cases.push(SwitchExprCase {
                        labels: std::mem::take(&mut pending_labels),
                        value: unsupported_expr_node(
                            child,
                            "switch expression labels without value",
                        ),
                    });
                }
                cases.push(parse_switch_expr_rule(child, source));
            }
            "switch_block_statement_group" => {
                let group = parse_switch_expr_yield_group(child, source);
                pending_labels.extend(group.labels);
                if let Some(value) = group.value {
                    cases.push(SwitchExprCase {
                        labels: std::mem::take(&mut pending_labels),
                        value,
                    });
                }
            }
            _ => {}
        }
    }
    if !pending_labels.is_empty() {
        cases.push(SwitchExprCase {
            labels: pending_labels,
            value: unsupported_expr_node(node, "switch expression group without yield"),
        });
    }
    cases
}

fn parse_switch_expr_rule(node: tree_sitter::Node, source: &str) -> SwitchExprCase {
    let mut labels = Vec::new();
    let mut value = None;
    for child in named_children(node) {
        match child.kind() {
            "switch_label" => labels.extend(parse_switch_labels(child, source)),
            "expression_statement" => {
                value = first_named_child(child).map(|expr| parse_expr_node(expr, source));
            }
            "throw_statement" => {
                value = Some(unsupported_expr_node(
                    child,
                    "unsupported switch expression throw arm",
                ));
            }
            "block" => {
                value = Some(unsupported_expr_node(
                    child,
                    "unsupported switch expression block arm",
                ));
            }
            _ => {}
        }
    }
    SwitchExprCase {
        labels,
        value: value
            .unwrap_or_else(|| unsupported_expr_node(node, "switch expression rule without value")),
    }
}

struct ParsedSwitchExprYieldGroup {
    labels: Vec<SwitchLabel>,
    value: Option<Expr>,
}

fn parse_switch_expr_yield_group(
    node: tree_sitter::Node,
    source: &str,
) -> ParsedSwitchExprYieldGroup {
    let mut labels = Vec::new();
    let mut value = None;
    let mut unrepresented = None;
    for child in named_children(node) {
        match child.kind() {
            "switch_label" => labels.extend(parse_switch_labels(child, source)),
            "statement" => {
                if let Some(stmt) = first_named_non_comment_child(child)
                    && stmt.kind() == "yield_statement"
                {
                    if value.is_some() { unrepresented = Some(child); }
                    else { value = parse_yield_statement_value(stmt, source); }
                } else {
                    unrepresented = Some(child);
                }
            }
            "yield_statement" => {
                if value.is_some() { unrepresented = Some(child); }
                else { value = parse_yield_statement_value(child, source); }
            }
            "line_comment" | "block_comment" => {},
            _ => unrepresented = Some(child),
        }
    }
    // A case currently stores only its yielded value. Do not discard effects,
    // declarations or abrupt control flow and then publish a later yield as if
    // it represented the whole original group. In particular, source TYPE sites
    // in a discarded statement must never borrow the retained value's identity.
    if let Some(child) = unrepresented {
        value = Some(unsupported_expr_node(child, "switch expression group requires statement-arm lowering"));
    }
    ParsedSwitchExprYieldGroup { labels, value }
}

fn parse_yield_statement_value(node: tree_sitter::Node, source: &str) -> Option<Expr> {
    first_named_non_comment_child(node).map(|expr| parse_expr_node(expr, source))
}

fn parse_array_creation_expr(node: tree_sitter::Node, source: &str) -> Expr {
    let mut element_type = node
        .child_by_field_name("type")
        .map(|node| parse_type_node(node, source))
        .unwrap_or_else(|| JavaType::Unknown("array".to_string()));
    // Tree-sitter separates dimensions with expressions from trailing empty
    // dimensions. In `new double[n][][]`, `double` is the `type`, `[n]` is a
    // `dimensions_expr`, and `[][]` is a `dimensions` node. Preserve those
    // empty dimensions in the element type: the allocated outer array's
    // elements have type `double[][]` and initially contain Java null.
    let trailing_dimensions = named_children(node)
        .into_iter()
        .flat_map(|child| {
            if child.kind() == "dimensions_expr" {
                named_children(child)
            } else {
                vec![child]
            }
        })
        .filter(|child| child.kind() == "dimensions")
        .map(dimensions_node_depth)
        .sum::<usize>();
    for _ in 0..trailing_dimensions {
        element_type = JavaType::Array(Box::new(element_type));
    }
    let initializer = named_children(node)
        .into_iter()
        .find(|child| child.kind() == "array_initializer")
        .map(|initializer| parse_array_initializer_elements(initializer, source));
    // For initializer syntax, one empty `[]` denotes the array being
    // constructed rather than an additional dimension of its element type.
    // Tree-sitter reports that bracket pair as a trailing `dimensions` node
    // for user-defined types (while some built-in types arrive already
    // normalized). Keep any remaining pairs as the element's array rank:
    // `new Item[] {...}` has element `Item`, and `new Item[][] {...}` has
    // element `Item[]`.
    if initializer.is_some()
        && trailing_dimensions > 0
        && let JavaType::Array(element) = element_type
    {
        element_type = *element;
    }
    let dimensions = named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "dimensions_expr")
        .flat_map(|child| named_children(child).into_iter())
        .filter(|child| child.kind() != "dimensions")
        .map(|child| parse_expr_node(child, source))
        .collect();
    Expr::ArrayCreation {
        element_type,
        dimensions,
        initializer,
    }
}

/// Use only the update node's own operator token. An operand may contain
/// another update or a comment containing "--" with independent semantics.
fn parse_update_expr_node(node: tree_sitter::Node, source: &str) -> Expr {
    let Some(operand)=first_named_non_comment_child(node) else {
        return unsupported_expr_node(node,"update_expression without operand");
    };
    let mut cursor=node.walk();
    let operator=node.children(&mut cursor).find(|child|matches!(child.kind(),"++"|"--"));
    let Some(operator)=operator else {
        return unsupported_expr_node(node,"update_expression without operator");
    };
    let prefix=operator.start_byte()<operand.start_byte();
    let op=match (operator.kind(),prefix) {
        ("++",true)=>UnaryOp::PreInc,
        ("--",true)=>UnaryOp::PreDec,
        ("++",false)=>UnaryOp::PostInc,
        ("--",false)=>UnaryOp::PostDec,
        _=>unreachable!("selected update operator token"),
    };
    if prefix {
        Expr::Unary{op,expr:Box::new(parse_expr_node(operand,source))}
    } else {
        parse_postfix_update_operand(operand,source,op)
    }
}

fn parse_postfix_update_operand(operand:tree_sitter::Node,source:&str,op:UnaryOp)->Expr {
    // The CST can attach postfix outside a direct cast: `(int) value++`.
    // Java updates the original value, then casts the old value. Descend only
    // direct cast CST nodes; parentheses around a cast are an lvalue barrier,
    // and must not make invalid `((int) value)++` a valid update of value.
    if operand.kind()=="cast_expression" {
        let Some(value)=operand.child_by_field_name("value") else {
            return unsupported_expr_node(operand,"cast update operand without value");
        };
        Expr::Cast {
            origin: parsed_type_operation_origin(span(operand), crate::original_java_authority::TypeOperationKind::Cast),
            ty:parse_cast_type_node(operand,source),
            expr:Box::new(parse_postfix_update_operand(value,source,op)),
        }
    } else {
        Expr::Unary{op,expr:Box::new(parse_expr_node(operand,source))}
    }
}

fn parse_cast_type_node(node: tree_sitter::Node, source: &str) -> JavaType {
    // The `type` field is authoritative. This used to prefer a re-parse of the
    // text between the cast parentheses whenever that produced an array or a
    // generic type, because `parse_array_type_node` dropped a dimension on
    // `int[][]` — a workaround for that bug, not a reason to parse types from
    // text. With the dimension bug fixed the tree and the text agree on every
    // shape the probes cover, so the text path is gone. The grammar repeats
    // this field for intersection bounds; every ordered bound is semantic.
    let bounds = field_children(node, "type").into_iter()
        .map(|ty| parse_type_node(ty, source)).collect::<Vec<_>>();
    match bounds.len() {
        0 => JavaType::Unknown("cast".to_string()),
        1 => bounds.into_iter().next().expect("one original cast type"),
        _ => JavaType::Intersection(bounds),
    }
}

fn parse_array_initializer_elements(node: tree_sitter::Node, source: &str) -> Vec<Expr> {
    named_children(node)
        .into_iter()
        .filter(|child| !matches!(child.kind(), "line_comment" | "block_comment"))
        .map(|child| parse_expr_node(child, source))
        .collect()
}

fn parse_instance_initializer(
    node: tree_sitter::Node, source: &str, diagnostics: &mut DiagnosticBag,
) -> crate::java_ir::InstanceInitializerDecl {
    let body = parse_block_like(node, source, diagnostics);
    crate::semantic_analysis::walk_block_stmts(&body, &mut |statement| {
        if matches!(statement, Stmt::Return(_) | Stmt::ConstructorInvocation { .. }) {
            diagnostics.error("invalid_instance_initializer_control", "an instance initializer cannot return or invoke this/super as a constructor");
        }
    });
    crate::java_ir::InstanceInitializerDecl::new(body, span(node))
}

fn parse_anonymous_class_body(node: tree_sitter::Node, source: &str) -> Vec<Member> {
    let mut members = Vec::new();
    let mut diagnostics = DiagnosticBag::new();
    for child in named_children(node) {
        match child.kind() {
            "block" => members.push(Member::InstanceInitializer(
                parse_instance_initializer(child, source, &mut diagnostics),
            )),
            "field_declaration" => members.extend(parse_field_decl(child, source)),
            "method_declaration" => {
                members.push(Member::Method(parse_method_decl(
                    child,
                    source,
                    &mut diagnostics,
                )));
            }
            "constructor_declaration" => {
                members.push(Member::Constructor(parse_constructor_decl(
                    child,
                    source,
                    &mut diagnostics,
                )));
            }
            "class_declaration" => {
                members.push(Member::Type(parse_class_decl(
                    child,
                    source,
                    &mut diagnostics,
                )));
            }
            "interface_declaration" => {
                members.push(Member::Type(parse_interface_decl(
                    child,
                    source,
                    &mut diagnostics,
                )));
            }
            "record_declaration" => {
                members.push(Member::Type(parse_record_decl(
                    child,
                    source,
                    &mut diagnostics,
                )));
            }
            _ => {
                if let Some(member) = unsupported_member_for_node(child) {
                    members.push(member);
                }
            }
        }
    }
    members
}

fn parse_lambda_node(node: tree_sitter::Node, source: &str) -> Expr {
    let params = node
        .child_by_field_name("parameters")
        .map(|params| parse_lambda_params(params, source))
        .unwrap_or_default();
    let mut diagnostics = DiagnosticBag::new();
    let body = node
        .child_by_field_name("body")
        .map(|body| {
            if body.kind() == "block" {
                LambdaBody::Block(parse_block_like(body, source, &mut diagnostics))
            } else {
                LambdaBody::Expr(Box::new(parse_expr_node(body, source)))
            }
        })
        .unwrap_or_else(|| {
            LambdaBody::Expr(Box::new(unsupported_expr_node(
                node,
                "lambda_expression without body",
            )))
        });
    Expr::Lambda { params, body, origin: crate::original_java_authority::FunctionalExprOrigin::parsed(span(node)) }
}

fn parse_lambda_params(node: tree_sitter::Node, source: &str) -> Vec<LambdaParam> {
    match node.kind() {
        "identifier" => vec![LambdaParam {
            binding: None,
            name: to_snake_case(text(node, source)),
            source_name: expression_identifier_name(text(node, source)),
            ty: None,
        }],
        "inferred_parameters" => named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "identifier")
            .map(|id| LambdaParam {
                binding: None,
                name: to_snake_case(text(id, source)),
                source_name: expression_identifier_name(text(id, source)),
                ty: None,
            })
            .collect(),
        "formal_parameters" => parse_params_node(node, source)
            .into_iter()
            .map(|param| LambdaParam {
                binding: None,
                name: param.name,
                source_name: param.source_name,
                ty: Some(param.ty),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_method_reference_node(node: tree_sitter::Node, source: &str) -> Expr {
    let raw = text(node, source);
    let (target, method) = raw
        .rsplit_once("::")
        .map(|(target, method)| (target.trim().to_string(), method.trim().to_string()))
        .unwrap_or_else(|| (raw.to_string(), "unknown".to_string()));
    let receiver = (method != "new")
        .then(|| named_children(node).into_iter().next())
        .flatten()
        .filter(|node| {
            if CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get) && node.kind()=="identifier" {
                return true;
            }
            !matches!(
                node.kind(),
                "identifier"
                    | "type_identifier"
                    | "scoped_type_identifier"
                    | "generic_type"
                    | "array_type"
            )
        })
        .map(|node| Box::new(parse_expr_node(node, source)));
    Expr::MethodReference {
        origin: crate::original_java_authority::FunctionalExprOrigin::parsed(span(node)),
        target,
        method,
        receiver,
    }
}

fn parse_arg_list(node: tree_sitter::Node, source: &str) -> Vec<Expr> {
    named_children(node)
        .into_iter()
        .filter(|arg| !matches!(arg.kind(), "line_comment" | "block_comment"))
        .map(|arg| parse_expr_node(arg, source))
        .collect()
}

pub fn parse_type(src: &str) -> JavaType {
    parse_type_text(src)
}

pub fn parse_hierarchy_type(src: &str) -> JavaType {
    parse_hierarchy_type_text(src)
}

fn parse_type_node(node: tree_sitter::Node, source: &str) -> JavaType {
    match node.kind() {
        "void_type" => JavaType::Void,
        "boolean_type" => JavaType::Primitive(PrimitiveType::Boolean),
        "integral_type" | "floating_point_type" => parse_primitive_type_node(node, source)
            .unwrap_or_else(|| parse_type_text(text(node, source))),
        "type_identifier" | "identifier" | "scoped_type_identifier" | "scoped_identifier" => {
            parse_named_type_node(node, source)
        }
        "array_type" => parse_array_type_node(node, source)
            .unwrap_or_else(|| parse_type_text(text(node, source))),
        "generic_type" => parse_generic_type_node(node, source)
            .unwrap_or_else(|| parse_type_text(text(node, source))),
        "wildcard" => parse_wildcard_type_node(node, source)
            .unwrap_or_else(|| parse_type_text(text(node, source))),
        "annotated_type" => parse_annotated_type_node(node, source)
            .unwrap_or_else(|| parse_type_text(text(node, source))),
        // Defensive: every type-level node kind the grammar produces is
        // handled above. Instrumented over the corpus and the type-shape
        // probes at **0 hits**, so this is not a live text path — but it is
        // kept rather than turned into a diagnostic, because the sample here
        // is 248 files and the real corpora are much larger.
        _ => parse_type_text(text(node, source)),
    }
}

fn parse_primitive_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    Some(JavaType::Primitive(match text(node, source).trim() {
        "byte" => PrimitiveType::Byte,
        "short" => PrimitiveType::Short,
        "char" => PrimitiveType::Char,
        "int" => PrimitiveType::Int,
        "long" => PrimitiveType::Long,
        "float" => PrimitiveType::Float,
        "double" => PrimitiveType::Double,
        _ => return None,
    }))
}

fn parse_named_type_node(node: tree_sitter::Node, source: &str) -> JavaType {
    let raw = text(node, source);
    if raw.contains('<') {
        // A named-type node whose own text carries type arguments: the
        // `generic_type` handler owns that shape, so this is a defensive path.
        // Measured at 0 hits across the corpus and the type-shape probes.
        return parse_type_text(raw);
    }
    let name = java_type_name_from_parse_tree_node(node, raw);
    if name == "String" {
        JavaType::String
    } else {
        JavaType::Named {
            name,
            args: Vec::new(),
        }
    }
}

fn java_type_name_from_parse_tree_node(node: tree_sitter::Node, raw: &str) -> String {
    if preserve_explicit_runtime_type_name(raw.trim()) {
        return raw.trim().to_string();
    }
    if matches!(node.kind(), "scoped_type_identifier" | "scoped_identifier")
        && explicit_source_package_qualified_type_name(raw)
    {
        return raw.trim().to_string();
    }
    java_type_name_suffix(raw)
}

fn explicit_source_package_qualified_type_name(raw: &str) -> bool {
    let mut parts = raw
        .split('.')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let Some(first) = parts.next() else {
        return false;
    };
    if matches!(first, "java" | "javax") {
        return false;
    }
    first
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_lowercase())
        && parts.any(|part| {
            part.chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_uppercase())
        })
}

fn parse_array_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    let element = node
        .child_by_field_name("element")
        .or_else(|| node.child_by_field_name("type"))
        .or_else(|| {
            named_children(node).into_iter().find(|child| {
                !matches!(
                    child.kind(),
                    "dimensions" | "annotation" | "marker_annotation"
                )
            })
        })?;
    // `int[][]` is one `array_type` whose `dimensions` child carries *both*
    // pairs of brackets, not two nested `array_type` nodes. Wrapping once
    // dropped a dimension, which is why `parse_cast_type_node` preferred a
    // text re-parse over this result — a workaround for this bug rather than a
    // reason to keep parsing types from text.
    let depth = array_type_node_dimension_depth(node).max(1);
    let mut ty = parse_type_node(element, source);
    for _ in 0..depth {
        ty = JavaType::Array(Box::new(ty));
    }
    Some(ty)
}

/// Number of `[]` pairs directly on an `array_type` node, read from the token
/// stream rather than from the node's source text.
fn array_type_node_dimension_depth(node: tree_sitter::Node) -> usize {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| child.kind() == "dimensions")
        .map(dimensions_node_depth)
        .sum()
}

fn dimensions_node_depth(dimensions: tree_sitter::Node) -> usize {
    let mut cursor = dimensions.walk();
    dimensions
        .children(&mut cursor)
        .filter(|token| token.kind() == "[")
        .count()
}

fn parse_generic_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    let base = node.child_by_field_name("type").or_else(|| {
        named_children(node)
            .into_iter()
            .find(|child| child.kind() != "type_arguments")
    })?;
    let args_node = node.child_by_field_name("arguments").or_else(|| {
        named_children(node)
            .into_iter()
            .find(|child| child.kind() == "type_arguments")
    })?;
    let JavaType::Named { name, .. } = parse_type_node(base, source) else {
        return None;
    };
    Some(JavaType::Named {
        name,
        args: parse_type_arguments_node(args_node, source),
    })
}

fn parse_type_arguments_node(node: tree_sitter::Node, source: &str) -> Vec<JavaType> {
    let args: Vec<JavaType> = named_children(node)
        .into_iter()
        .filter(|child| {
            !matches!(
                child.kind(),
                "line_comment" | "block_comment" | "annotation" | "marker_annotation"
            )
        })
        .map(|child| parse_type_node(child, source))
        .collect();
    if !args.is_empty() {
        return args;
    }
    let raw = text(node, source).trim();
    let inner = raw
        .strip_prefix('<')
        .and_then(|raw| raw.strip_suffix('>'))
        .unwrap_or(raw)
        .trim();
    split_top_level_commas(inner)
        .into_iter()
        .map(|part| parse_type_text(part.trim()))
        .collect()
}

fn parse_wildcard_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    let raw = text(node, source).trim();
    if raw == "?" {
        return Some(JavaType::Wildcard(None));
    }
    let bound = node
        .child_by_field_name("bound")
        .or_else(|| named_children(node).into_iter().last())?;
    if raw.contains(" extends ") {
        Some(JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
            parse_type_node(bound, source),
        )))))
    } else if raw.contains(" super ") {
        Some(JavaType::Wildcard(Some(WildcardBound::Super(Box::new(
            parse_type_node(bound, source),
        )))))
    } else {
        None
    }
}

fn parse_annotated_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    named_children(node)
        .into_iter()
        .rev()
        .find(|child| !matches!(child.kind(), "annotation" | "marker_annotation"))
        .map(|child| parse_type_node(child, source))
}

fn parse_instanceof_expr_node(node: tree_sitter::Node, source: &str) -> Expr {
    let right = node.child_by_field_name("right");
    let pattern = node.child_by_field_name("pattern");
    if pattern.is_some_and(instanceof_pattern_requires_destructuring)
        || right.is_some_and(instanceof_pattern_requires_destructuring)
    {
        return unsupported_expr_node(node, "unsupported instanceof record or unnamed pattern");
    }
    Expr::InstanceOf {
        origin: parsed_type_operation_origin(span(node), crate::original_java_authority::TypeOperationKind::InstanceOf),
        expr: Box::new(
            node.child_by_field_name("left")
                .map(|left| parse_expr_node(left, source))
                .unwrap_or_else(|| {
                    unsupported_expr_node(node, "instanceof_expression without left operand")
                }),
        ),
        ty: right
            .map(|right| parse_type_node(right, source))
            .unwrap_or_else(|| JavaType::Unknown("instanceof".to_string())),
        binding: node
            .child_by_field_name("name")
            .map(|name| text(name, source).to_string()),
    }
}

fn instanceof_pattern_requires_destructuring(node: tree_sitter::Node) -> bool {
    if matches!(
        node.kind(),
        "record_pattern"
            | "record_pattern_body"
            | "record_pattern_component"
            | "underscore_pattern"
    ) {
        return true;
    }
    named_children(node)
        .into_iter()
        .any(instanceof_pattern_requires_destructuring)
}

fn parse_class_literal_type_node(node: tree_sitter::Node, source: &str) -> JavaType {
    let raw = text(node, source).trim();
    if let Some(raw_ty) = raw.strip_suffix(".class") {
        let raw_ty = raw_ty.trim();
        if explicit_source_package_qualified_type_name(raw_ty) {
            return parse_new_type_text(raw_ty);
        }
    }
    first_named_child(node)
        .map(|ty| parse_type_node(ty, source))
        .unwrap_or_else(|| JavaType::Unknown("class".to_string()))
}

fn parse_new_type_node(node: tree_sitter::Node, source: &str) -> JavaType {
    let raw = text(node, source).trim();
    parse_new_type_text(raw)
}

fn parse_new_type_text(raw: &str) -> JavaType {
    let mut ty = parse_type_text(raw);
    if type_text_starts_with_type_like_segment(raw)
        || explicit_source_package_qualified_type_name(raw)
    {
        if let JavaType::Named { name, .. } | JavaType::Unknown(name) = &mut ty {
            *name = raw.to_string();
        }
    }
    ty
}

fn parse_object_creation_type_node(node: tree_sitter::Node, source: &str) -> Option<JavaType> {
    let parsed_child = node
        .child_by_field_name("type")
        .map(|node| parse_new_type_node(node, source));
    let args = node.child_by_field_name("arguments")?;
    let prefix = source.get(node.start_byte()..args.start_byte())?;
    let raw_prefix = prefix.trim();
    let raw = raw_prefix
        .strip_prefix("new")
        .or_else(|| raw_prefix.split_once(".new").map(|(_, ty)| ty))
        .map(str::trim)?;
    if raw.is_empty() {
        return parsed_child;
    }
    let raw_ty = parse_new_type_text(raw);
    match (&parsed_child, &raw_ty) {
        (
            Some(JavaType::Named { name: parsed, .. } | JavaType::Unknown(parsed)),
            JavaType::Named { name: raw, .. } | JavaType::Unknown(raw),
        ) if raw.len() > parsed.len() && raw.starts_with(parsed) => Some(raw_ty),
        (None, _) => Some(raw_ty),
        _ => parsed_child,
    }
}

fn parse_object_creation_qualifier_node(node: tree_sitter::Node, source: &str) -> Option<Expr> {
    let args = node.child_by_field_name("arguments")?;
    let prefix = source.get(node.start_byte()..args.start_byte())?.trim();
    let (qualifier, _) = prefix.split_once(".new")?;
    let qualifier = qualifier.trim();
    (!qualifier.is_empty()).then(|| parse_expr(qualifier))
}

fn type_text_starts_with_type_like_segment(raw: &str) -> bool {
    raw.split(['.', '<', '['])
        .next()
        .and_then(|segment| segment.trim().chars().next())
        .is_some_and(|ch| ch.is_ascii_uppercase())
        && raw.contains('.')
        && !raw.contains('<')
}

fn parse_hierarchy_type_text(src: &str) -> JavaType {
    let mut src = src.trim();
    while let Some(rest) = src.strip_prefix("final ") {
        src = rest.trim_start();
    }
    src = src
        .trim_start_matches("extends")
        .trim_start_matches("implements")
        .trim();
    if let Some(bound) = src.strip_prefix("? extends ") {
        return JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
            parse_hierarchy_type_text(bound),
        ))));
    }
    if let Some(bound) = src.strip_prefix("? super ") {
        return JavaType::Wildcard(Some(WildcardBound::Super(Box::new(
            parse_hierarchy_type_text(bound),
        ))));
    }
    if let Some(inner) = src.strip_suffix("[]") {
        return JavaType::Array(Box::new(parse_hierarchy_type_text(inner)));
    }
    if let Some(open) = src.find('<') {
        let close = matching_angle_close(src, open).unwrap_or(src.len());
        let name = src[..open].trim().to_string();
        let inner = src[open + 1..close].trim();
        return JavaType::Named {
            name,
            args: split_top_level_commas(inner)
                .into_iter()
                .map(|part| parse_hierarchy_type_text(part.trim()))
                .collect(),
        };
    }
    // Keep explicit qualification in hierarchy arguments. Native physical
    // projection is selected later from its semantic owner contract; losing
    // this spelling here can capture an unrelated source/binder String.
    // A hierarchy edge retains its qualified owner with or without type
    // arguments. Dropping the package only for a non-generic edge confuses
    // foreign/source parents with same-leaf native interfaces.
    if src.contains('.') {
        return JavaType::Named {
            name: src.to_string(),
            args: Vec::new(),
        };
    }
    parse_type_text(src)
}

/// Parses a type from **text**.
///
/// Legitimate only for genuinely text-sourced types — `javalibs` signatures and
/// external pack manifests. Source types come from the parse tree via
/// [`parse_type_node`]; see
/// `claude_audits/0022-types-are-reparsed-from-source-text.md`.
fn parse_type_text(src: &str) -> JavaType {
    let mut src = src.trim();
    while let Some(rest) = src.strip_prefix("final ") {
        src = rest.trim_start();
    }
    if let Some(inner) = src.strip_suffix("[]") {
        return JavaType::Array(Box::new(parse_type_text(inner)));
    }
    match src {
        "void" => JavaType::Void,
        "boolean" => JavaType::Primitive(PrimitiveType::Boolean),
        "byte" => JavaType::Primitive(PrimitiveType::Byte),
        "short" => JavaType::Primitive(PrimitiveType::Short),
        "char" => JavaType::Primitive(PrimitiveType::Char),
        "int" => JavaType::Primitive(PrimitiveType::Int),
        "long" => JavaType::Primitive(PrimitiveType::Long),
        "float" => JavaType::Primitive(PrimitiveType::Float),
        "double" => JavaType::Primitive(PrimitiveType::Double),
        "String" => JavaType::String,
        "?" => JavaType::Wildcard(None),
        _ => {
            if let Some(rest) = src.strip_prefix("? extends ") {
                return JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
                    parse_type_text(rest),
                ))));
            }
            if let Some(rest) = src.strip_prefix("? super ") {
                return JavaType::Wildcard(Some(WildcardBound::Super(Box::new(parse_type_text(
                    rest,
                )))));
            }
            if let Some(open) = src.find('<') {
                if let Some(close) = matching_angle_close(src, open)
                    && let Some(inner_suffix) = src
                        .get(close + 1..)
                        .and_then(|suffix| suffix.strip_prefix('.'))
                    && !inner_suffix.trim().is_empty()
                {
                    return parse_type_text(inner_suffix.trim());
                }
                let name = java_type_name_suffix(src[..open].trim());
                let inner = src[open + 1..src.rfind('>').unwrap_or(src.len())].trim();
                return JavaType::Named {
                    name,
                    args: split_top_level_commas(inner)
                        .into_iter()
                        .map(|part| parse_type_text(part.trim()))
                        .collect(),
                };
            }
            JavaType::Named {
                name: java_type_name_suffix(src),
                args: Vec::new(),
            }
        }
    }
}

fn java_type_name_suffix(src: &str) -> String {
    let src = src.trim();
    if preserve_explicit_runtime_type_name(src) || explicit_source_package_qualified_type_name(src) {
        return src.to_string();
    }
    let mut suffix = Vec::new();
    for part in src.split('.') {
        let part = part.trim();
        if part
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
        {
            suffix.push(part);
        } else if !suffix.is_empty() {
            suffix.push(part);
        }
    }
    if suffix.is_empty() {
        src.rsplit('.').next().unwrap_or(src).trim().to_string()
    } else {
        suffix.join(".")
    }
}

fn preserve_explicit_runtime_type_name(src: &str) -> bool {
    // An explicitly qualified platform descriptor is authority before any
    // runtime backend is selected. Unknown native types must not collapse
    // into an unrelated parsed source owner with the same leaf name.
    if src.starts_with("java.") || src.starts_with("javax.") {
        return true;
    }
    // The same intrinsic carrier registry owns both clone semantics and
    // qualification. Do not erase a platform owner before lexical binding.
    if src.starts_with("java.")
        && crate::stdlib::NATIVE_SHARED_REFERENCE_TYPES
            .contains(&crate::stdlib::canonical_external_receiver_type_key(src).as_str())
    {
        return true;
    }
    // A qualified platform exception must remain distinct from a lexical
    // source declaration with the same leaf name, through resolution.
    if crate::stdlib::jdk_exception_binary_name(src).is_some_and(|binary| binary == src) {
        return true;
    }
    // Qualification distinguishes a real platform wrapper from a lexical
    // type parameter with the same simple spelling. Keep that evidence until
    // binder normalization and source-name resolution have run.
    // Object also determines whether equals is the native virtual protocol or
    // merely a source overload. Retain non-platform owners too, including
    // javax-prefixed source names that the general name shortening excludes.
    if src.rsplit_once('.').is_some_and(|(_, name)| {
        name == "Object"
            || name == "ByteBuffer"
            || crate::java_append_plan::NATIVE_BUILDER_TYPES.contains(&name)
    }) {
        return true;
    }
    if src
        .strip_prefix("java.lang.")
        .is_some_and(|name| crate::stdlib::boxed_primitive_type(name).is_some())
    {
        return true;
    }
    // A genuine Optional declaration must retain its Java owner before
    // storage introduces a separate nullable-reference carrier. The owner
    // also distinguishes it from a same-named source class or parameter.
    if matches!(src, "java.util.Optional" | "java.util.OptionalInt"
        | "java.util.OptionalLong" | "java.util.OptionalDouble")
    {
        return true;
    }
    // Retained stream contracts must keep their native owner through lexical
    // binding, including returns from generic/default source methods. A
    // source Stream (or primitive-stream lookalike) cannot own an explicitly
    // qualified platform declaration.
    if matches!(src, "java.util.stream.Stream" | "java.util.stream.IntStream"
        | "java.util.stream.LongStream" | "java.util.stream.DoubleStream")
    {
        return true;
    }
    matches!(
        src,
        "java.io.InputStream"
            | "java.io.OutputStream"
            | "java.io.FilterInputStream"
            | "java.io.FilterOutputStream"
            | "java.io.FileInputStream"
            | "java.io.FileOutputStream"
            | "java.io.BufferedInputStream"
            | "java.io.BufferedOutputStream"
            | "java.io.ByteArrayInputStream"
            | "java.io.ByteArrayOutputStream"
            | "java.io.DataInputStream"
            | "java.io.ObjectInputStream"
            | "java.io.ObjectOutputStream"
            | "java.io.PushbackInputStream"
            | "java.io.SequenceInputStream"
    )
}

/// Expression-only helper used by unit tests and small resolver tests.
/// Normal source parsing flows through tree-sitter `parse_java_source`.
pub fn parse_expr(src: &str) -> Expr {
    let wrapped = format!("class __Expr {{ void __m() {{ Object __x = {src}; }} }}");
    let parsed = parse_java_source(&wrapped);
    parsed
        .program
        .types
        .first()
        .and_then(|ty| {
            ty.members.iter().find_map(|member| match member {
                Member::Method(method) => method.body.as_ref(),
                _ => None,
            })
        })
        .and_then(|body| body.statements.first())
        .and_then(|stmt| match stmt {
            Stmt::VarDecl {
                initializer: Some(expr),
                ..
            } => Some(expr.clone()),
            _ => None,
        })
        .unwrap_or_else(|| {
            unsupported_expr_reason(format!(
                "unsupported Java expression parse helper input: {src}"
            ))
        })
}

fn collect_syntax_diagnostics(node: tree_sitter::Node, diagnostics: &mut DiagnosticBag) {
    if node.is_error() {
        diagnostics.push(
            crate::diagnostics::Severity::Error,
            "java_syntax_error",
            format!("Java syntax error near {}", node.kind()),
            Some(span(node)),
        );
    } else if node.is_missing() {
        diagnostics.push(
            crate::diagnostics::Severity::Error,
            "java_syntax_missing",
            format!("Java syntax error: missing {}", node.kind()),
            Some(span(node)),
        );
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_syntax_diagnostics(child, diagnostics);
    }
}

fn parse_modifiers(node: tree_sitter::Node, source: &str) -> Vec<Modifier> {
    let Some(modifiers) = named_children(node)
        .into_iter()
        .find(|child| child.kind() == "modifiers")
    else {
        return Vec::new();
    };
    let raw = text(modifiers, source);
    let mut out = Vec::new();
    for token in raw.split_whitespace() {
        match token {
            "public" => out.push(Modifier::Public),
            "protected" => out.push(Modifier::Protected),
            "private" => out.push(Modifier::Private),
            "static" => out.push(Modifier::Static),
            "synchronized" => out.push(Modifier::Synchronized),
            "volatile" => out.push(Modifier::Volatile),
            "native" => out.push(Modifier::Native),
            "final" => out.push(Modifier::Final),
            "sealed" => out.push(Modifier::Sealed),
            "abstract" => out.push(Modifier::Abstract),
            _ => {}
        }
    }
    out
}

fn parse_integer_literal(src: &str) -> Expr {
    let src = src.replace('_', "");
    if let Some(num) = src.strip_suffix('L').or_else(|| src.strip_suffix('l')) {
        parse_java_integer_digits_i64(num, true)
            .map(Literal::Long)
            .map(Expr::Literal)
            .unwrap_or_else(|_| {
                unsupported_expr_reason(format!("invalid Java integer literal: {src}"))
            })
    } else {
        match parse_java_integer_digits_i64(&src, false) {
            Ok(value) => match i32::try_from(value) {
                Ok(value) => Expr::Literal(Literal::Int(value)),
                Err(_) if integer_literal_allows_twos_complement_int(&src) => {
                    parse_java_integer_digits_u32(&src)
                        .map(|value| Expr::Literal(Literal::Int(value as i32)))
                        .unwrap_or_else(|_| {
                            unsupported_expr_reason(format!("invalid Java integer literal: {src}"))
                        })
                }
                Err(_) => unsupported_expr_reason(format!("invalid Java integer literal: {src}")),
            },
            Err(_) => unsupported_expr_reason(format!("invalid Java integer literal: {src}")),
        }
    }
}

fn integer_literal_allows_twos_complement_int(src: &str) -> bool {
    src.starts_with("0x")
        || src.starts_with("0X")
        || src.starts_with("0b")
        || src.starts_with("0B")
        || (src.len() > 1 && src.starts_with('0'))
}

fn parse_java_integer_digits_u32(src: &str) -> Result<u32, std::num::ParseIntError> {
    let (digits, radix) =
        if let Some(rest) = src.strip_prefix("0x").or_else(|| src.strip_prefix("0X")) {
            (rest, 16)
        } else if let Some(rest) = src.strip_prefix("0b").or_else(|| src.strip_prefix("0B")) {
            (rest, 2)
        } else if src.len() > 1 && src.starts_with('0') {
            (&src[1..], 8)
        } else {
            (src, 10)
        };
    u32::from_str_radix(digits, radix)
}

fn parse_java_integer_digits_i64(
    src: &str,
    allow_twos_complement_long: bool,
) -> Result<i64, std::num::ParseIntError> {
    let (digits, radix) =
        if let Some(rest) = src.strip_prefix("0x").or_else(|| src.strip_prefix("0X")) {
            (rest, 16)
        } else if let Some(rest) = src.strip_prefix("0b").or_else(|| src.strip_prefix("0B")) {
            (rest, 2)
        } else if src.len() > 1 && src.starts_with('0') {
            (&src[1..], 8)
        } else {
            (src, 10)
        };
    match i64::from_str_radix(digits, radix) {
        Ok(value) => Ok(value),
        Err(err) if allow_twos_complement_long && radix != 10 => u64::from_str_radix(digits, radix)
            .map(|value| value as i64)
            .map_err(|_| err),
        Err(err) => Err(err),
    }
}

fn parse_decimal_floating_literal(src: &str) -> Expr {
    let src = src.replace('_', "");
    if let Some(num) = src.strip_suffix('f').or_else(|| src.strip_suffix('F')) {
        num.parse()
            .map(Literal::Float)
            .map(Expr::Literal)
            .unwrap_or_else(|_| {
                unsupported_expr_reason(format!("invalid Java floating-point literal: {src}"))
            })
    } else {
        let num = src
            .strip_suffix('d')
            .or_else(|| src.strip_suffix('D'))
            .unwrap_or(&src);
        num.parse()
            .map(Literal::Double)
            .map(Expr::Literal)
            .unwrap_or_else(|_| {
                unsupported_expr_reason(format!("invalid Java floating-point literal: {src}"))
            })
    }
}

fn parse_hex_floating_literal(src: &str) -> Expr {
    let src = src.replace('_', "");
    let (body, is_float) = match src.chars().last() {
        Some('f') | Some('F') => (&src[..src.len() - 1], true),
        Some('d') | Some('D') => (&src[..src.len() - 1], false),
        _ => (src.as_str(), false),
    };
    let parsed = if is_float {
        crate::java_float_parse::java_float_parse_f32(body).map(Literal::Float)
    } else {
        crate::java_float_parse::java_float_parse_f64(body).map(Literal::Double)
    };
    parsed.map(Expr::Literal).unwrap_or_else(|_| {
        unsupported_expr_reason(format!("invalid Java hex floating-point literal: {src}"))
    })
}

fn parse_compound_assignment_op(op: Option<&str>) -> Option<crate::java_ir::CompoundAssignmentOp> {
    use crate::java_ir::CompoundAssignmentOp as Op;
    Some(match op {
        Some("+=")=>Op::Add,Some("-=")=>Op::Sub,Some("*=")=>Op::Mul,
        Some("/=")=>Op::Div,Some("%=")=>Op::Rem,Some("&=")=>Op::BitAnd,
        Some("|=")=>Op::BitOr,Some("^=")=>Op::BitXor,Some("<<=")=>Op::Shl,
        Some(">>=")=>Op::Shr,Some(">>>=")=>Op::UShr,_=>return None,
    })
}

fn parse_binary_op(src: &str) -> Option<BinaryOp> {
    Some(match src {
        "+" => BinaryOp::Add,
        "-" => BinaryOp::Sub,
        "*" => BinaryOp::Mul,
        "/" => BinaryOp::Div,
        "%" => BinaryOp::Rem,
        "&" => BinaryOp::BitAnd,
        "|" => BinaryOp::BitOr,
        "^" => BinaryOp::BitXor,
        "<<" => BinaryOp::Shl,
        ">>" => BinaryOp::Shr,
        ">>>" => BinaryOp::UShr,
        "==" => BinaryOp::Eq,
        "!=" => BinaryOp::Ne,
        "<" => BinaryOp::Lt,
        "<=" => BinaryOp::Le,
        ">" => BinaryOp::Gt,
        ">=" => BinaryOp::Ge,
        "&&" => BinaryOp::And,
        "||" => BinaryOp::Or,
        _ => return None,
    })
}

fn type_name_text(node: tree_sitter::Node, source: &str) -> String {
    text(node, source)
        .trim()
        .trim_start_matches("extends")
        .trim_start_matches("implements")
        .trim()
        .to_string()
}

fn parse_type_name_list(node: tree_sitter::Node, source: &str) -> Vec<String> {
    let mut out = Vec::new();
    collect_type_names(node, source, &mut out);
    out
}

fn parse_permits(node: tree_sitter::Node, source: &str) -> Vec<String> {
    let raw = text(node, source);
    let Some((_, rest)) = raw.split_once(" permits ") else {
        return Vec::new();
    };
    let header = rest
        .split_once('{')
        .map(|(header, _)| header)
        .unwrap_or(rest)
        .trim();
    header
        .split(',')
        .map(|name| {
            name.split_whitespace()
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn parse_type_parameter_names(node: tree_sitter::Node, source: &str) -> Vec<String> {
    type_parameter_nodes(node)
        .into_iter()
        .filter_map(|param| type_parameter_name(param, source))
        .collect()
}

fn parse_type_parameter_bounds(node: tree_sitter::Node, source: &str) -> Vec<Option<JavaType>> {
    type_parameter_nodes(node)
        .into_iter()
        .map(|param| type_parameter_bound(param, source))
        .collect()
}

/// The `type_parameter` children of a declaration's `type_parameters` node.
///
/// Reading the tree rather than re-parsing the declaration text keeps nested
/// generics, annotations and intersection bounds intact — text scanning had to
/// rediscover all of that with `matching_angle_close` and comma splitting.
fn type_parameter_nodes(node: tree_sitter::Node) -> Vec<tree_sitter::Node> {
    let type_parameters = if node.kind() == "type_parameters" {
        Some(node)
    } else {
        named_children(node)
            .into_iter()
            .find(|child| child.kind() == "type_parameters")
    };
    let Some(type_parameters) = type_parameters else {
        return Vec::new();
    };
    named_children(type_parameters)
        .into_iter()
        .filter(|child| child.kind() == "type_parameter")
        .collect()
}

fn type_parameter_name(param: tree_sitter::Node, source: &str) -> Option<String> {
    named_children(param)
        .into_iter()
        .find(|child| child.kind() == "type_identifier" || child.kind() == "identifier")
        .map(|name| text(name, source).trim().to_string())
        .filter(|name| !name.is_empty())
}

fn type_parameter_bound(param: tree_sitter::Node, source: &str) -> Option<JavaType> {
    let bound = named_children(param)
        .into_iter()
        .find(|child| child.kind() == "type_bound")?;
    let mut bounds = named_children(bound)
        .into_iter()
        .map(|ty| parse_type_node(ty, source))
        .collect::<Vec<_>>();
    match bounds.len() {
        0 => None,
        1 => bounds.pop(),
        _ => Some(JavaType::Intersection(bounds)),
    }
}

fn matching_angle_close(src: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in src[open..].char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_type_names(node: tree_sitter::Node, source: &str, out: &mut Vec<String>) {
    match node.kind() {
        "type_identifier" | "scoped_type_identifier" | "generic_type" | "identifier" => {
            out.push(type_name_text(node, source));
        }
        _ => {
            for child in named_children(node) {
                collect_type_names(child, source, out);
            }
        }
    }
}

fn named_children<'a>(node: tree_sitter::Node<'a>) -> Vec<tree_sitter::Node<'a>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

fn field_children<'a>(node: tree_sitter::Node<'a>, field: &str) -> Vec<tree_sitter::Node<'a>> {
    let mut out = Vec::new();
    for idx in 0..node.child_count() {
        let Some(child) = node.child(idx as u32) else {
            continue;
        };
        if node.field_name_for_child(idx as u32) == Some(field) {
            out.push(child);
        }
    }
    out
}

fn first_named_child<'a>(node: tree_sitter::Node<'a>) -> Option<tree_sitter::Node<'a>> {
    named_children(node).into_iter().next()
}

fn first_named_non_comment_child<'a>(node: tree_sitter::Node<'a>) -> Option<tree_sitter::Node<'a>> {
    named_children(node)
        .into_iter()
        .find(|child| !matches!(child.kind(), "line_comment" | "block_comment"))
}

fn field_text(node: tree_sitter::Node, field: &str, source: &str) -> Option<String> {
    node.child_by_field_name(field)
        .map(|node| text(node, source).to_string())
}

fn text<'a>(node: tree_sitter::Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or("")
}

fn span(node: tree_sitter::Node) -> Span {
    Span::new(node.start_byte(), node.end_byte())
}

fn split_top_level_commas(src: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    for (idx, ch) in src.char_indices() {
        match ch {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&src[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if !src[start..].trim().is_empty() {
        parts.push(&src[start..]);
    }
    parts
}

pub(crate) fn to_snake_case(name: &str) -> String {
    let out = to_snake_case_unescaped(name);
    if crate::java_naming::rust_keyword_needs_rename(&out) {
        crate::java_naming::rename_non_rawable_rust_keyword(&out)
    } else {
        out
    }
}

pub(crate) fn to_snake_case_unescaped(name: &str) -> String {
    // Most names arrive already token-trimmed. Avoid the general pattern
    // searchers behind `trim`/`trim_start_matches` on that overwhelmingly
    // common path, while preserving their exact repeated-prefix behavior.
    let mut name = name;
    if name.chars().next().is_some_and(char::is_whitespace)
        || name.chars().next_back().is_some_and(char::is_whitespace)
    {
        name = name.trim();
    }
    while let Some(stripped) = name.strip_prefix("this.") {
        name = stripped;
    }
    // Uppercase characters can add an underscore.  Reserving the worst-case
    // ASCII size avoids repeated reallocations in the name-matching hot path;
    // names are short enough that the small temporary over-allocation is much
    // cheaper than growing the buffer several times.
    let mut out = String::with_capacity(name.len().saturating_mul(2));
    for (idx, ch) in name.chars().enumerate() {
        if ch == '.' {
            out.push('.');
        } else if ch.is_ascii_uppercase() {
            // These are single-byte ASCII separators. Looking at the final
            // byte avoids constructing two general substring searchers for
            // every uppercase character in this very hot naming helper.
            if idx > 0 && !matches!(out.as_bytes().last(), Some(b'_' | b'.')) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn type_suffix(ty: &JavaType, is_varargs: bool) -> String {
    let mut suffix = match ty {
        JavaType::Nullable(inner) => type_suffix(inner, false),
        JavaType::Void => "void".to_string(),
        JavaType::Primitive(p) => format!("{p:?}").to_ascii_lowercase(),
        JavaType::String => "string".to_string(),
        JavaType::Array(inner) => format!("{}_array", type_suffix(inner, false)),
        JavaType::Intersection(bounds) => bounds
            .iter()
            .map(|bound| type_suffix(bound, false))
            .collect::<Vec<_>>()
            .join("_and_"),
        JavaType::Named { name, .. } => to_snake_case(&java_type_suffix_name(name)),
        JavaType::Wildcard(_) => "wildcard".to_string(),
        JavaType::Unknown(raw) => to_snake_case(&java_type_suffix_name(raw)),
    };
    if is_varargs {
        suffix.push_str("_varargs");
    }
    suffix
}

fn java_type_suffix_name(name: &str) -> String {
    name.chars()
        .map(|ch| match ch {
            '.' | '$' | '<' | '>' | ',' | '?' | ' ' | '\t' | '\n' | '\r' => '_',
            _ => ch,
        })
        .collect()
}

#[cfg(test)]
mod naming_tests {
    #[test]
    fn sql_qualification_respects_lexical_types_and_explicit_owners() {
        use super::*;
        let named = |name: &str| JavaType::Named {
            name: name.into(),
            args: vec![],
        };
        for imports in ["import java.sql.ResultSet;", "import java.sql.*;"] {
            let parsed = parse_java_source(&format!(
                r#"{imports}
class Probe<ResultSet> {{
    ResultSet local;
    java.sql.ResultSet jdbc;
    <Connection> Probe(Connection value) {{}}
    <ResultSetMetaData> ResultSetMetaData method(ResultSet value) {{
        class Statement {{}}
        Statement local = null;
        java.sql.Statement jdbc = null;
        return null;
    }}
}}
"#
            ));
            assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            let owner = &parsed.program.types[0];
            for member in &owner.members {
                match member {
                    Member::Field(field) if field.name == "local" => {
                        assert_eq!(field.ty, named("ResultSet"))
                    }
                    Member::Field(field) if field.name == "jdbc" => {
                        assert_eq!(field.ty, named("java.sql.ResultSet"))
                    }
                    Member::Constructor(ctor) => assert_eq!(ctor.params[0].ty, named("Connection")),
                    Member::Method(method) => {
                        assert_eq!(method.return_type, named("ResultSetMetaData"));
                        assert_eq!(method.params[0].ty, named("ResultSet"));
                        let body = method.body.as_ref().unwrap();
                        for stmt in &body.statements {
                            if let Stmt::VarDecl { name, ty, .. } = stmt {
                                assert_eq!(
                                    *ty,
                                    named(if name == "local" {
                                        "Statement"
                                    } else {
                                        "java.sql.Statement"
                                    })
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let parsed = parse_java_source(
            "import java.sql.*; class ResultSet {} class Uses { ResultSet local; java.sql.ResultSet jdbc; }",
        );
        for member in &parsed.program.types[1].members {
            if let Member::Field(field) = member {
                assert_eq!(
                    field.ty,
                    named(if field.name == "local" {
                        "ResultSet"
                    } else {
                        "java.sql.ResultSet"
                    })
                );
            }
        }
    }

    #[test]
    fn generic_stream_optional_declarations_keep_explicit_platform_owners() {
        use super::*;
        let parsed = parse_java_source(r#"
            import java.util.function.Supplier;
            class Optional<T> {}
            class OptionalInt {}
            class OptionalLong {}
            class OptionalDouble {}
            class OptionalOwners {
                Optional<String> local;
                OptionalInt localInt;
                java.util.Optional<String> platform;
                Supplier<java.util.Optional<String>> supplier;
                java.util.Optional<String>[] array;
                java.util.OptionalInt ints;
                java.util.OptionalLong longs;
                java.util.OptionalDouble doubles;
                static java.util.Optional<String> pass(java.util.Optional<String> value) {
                    java.util.Optional<String> copy = value;
                    return copy;
                }
            }
        "#);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let owner = parsed.program.types.iter().find(|ty| ty.name == "OptionalOwners").unwrap();
        for (name, expected) in [
            ("local", "Optional<String>"), ("localInt", "OptionalInt"),
            ("platform", "java.util.Optional<String>"),
            ("supplier", "Supplier<java.util.Optional<String>>"),
            ("array", "java.util.Optional<String>[]"),
            ("ints", "java.util.OptionalInt"), ("longs", "java.util.OptionalLong"),
            ("doubles", "java.util.OptionalDouble"),
        ] {
            let rust_name = expression_identifier_name(name);
            let field = owner.members.iter().find_map(|member| match member {
                Member::Field(field) if field.name == rust_name => Some(field), _ => None,
            }).unwrap_or_else(|| panic!("missing parsed field {name}: {:?}", owner.members));
            assert_eq!(field.ty, parse_hierarchy_type(expected), "field {name}");
        }
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "pass" => Some(method), _ => None,
        }).unwrap();
        let expected = parse_hierarchy_type("java.util.Optional<String>");
        assert_eq!(method.return_type, expected);
        assert_eq!(method.params[0].ty, expected);
        let local = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
            Stmt::VarDecl { name, ty, .. } if name == "copy" => Some(ty), _ => None,
        }).unwrap();
        assert_eq!(local, &expected);
    }

    #[test]
    fn generic_stream_declarations_keep_explicit_platform_owners_under_source_shadows() {
        use super::*;
        let parsed = parse_java_source(r#"
            class StreamOwners {
                static class Stream<T> {}
                static class IntStream {}
                static class LongStream {}
                static class DoubleStream {}
                Stream<String> local;
                IntStream localInt;
                java.util.stream.Stream<String> platform;
                java.util.function.Supplier<java.util.stream.Stream<String>> nested;
                java.util.stream.Stream<String>[] array;
                java.util.stream.IntStream ints;
                java.util.stream.LongStream longs;
                java.util.stream.DoubleStream doubles;
                static java.util.stream.Stream<String> pass(java.util.stream.Stream<String> value) {
                    java.util.stream.Stream<String> copy = value;
                    return copy;
                }
                interface Factory<T> {
                    default java.util.stream.Stream<T> stream() { return null; }
                }
            }
        "#);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let owner = parsed.program.types.iter().find(|ty| ty.name == "StreamOwners").unwrap();
        for (name, expected) in [
            ("local", "Stream<String>"), ("localInt", "IntStream"),
            ("platform", "java.util.stream.Stream<String>"),
            ("nested", "java.util.function.Supplier<java.util.stream.Stream<String>>"),
            ("array", "java.util.stream.Stream<String>[]"),
            ("ints", "java.util.stream.IntStream"), ("longs", "java.util.stream.LongStream"),
            ("doubles", "java.util.stream.DoubleStream"),
        ] {
            let field = owner.members.iter().find_map(|member| match member {
                Member::Field(field) if field.name == expression_identifier_name(name) => Some(field),
                _ => None,
            }).unwrap_or_else(|| panic!("missing parsed field {name}"));
            assert_eq!(field.ty, parse_hierarchy_type(expected), "field {name}");
        }
        let method = owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "pass" => Some(method), _ => None,
        }).unwrap();
        let expected = parse_hierarchy_type("java.util.stream.Stream<String>");
        assert_eq!(method.return_type, expected);
        assert_eq!(method.params[0].ty, expected);
        let local = method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
            Stmt::VarDecl { name, ty, .. } if name == "copy" => Some(ty), _ => None,
        }).unwrap();
        assert_eq!(local, &expected);
        let factory = owner.members.iter().find_map(|member| match member {
            Member::Type(ty) if ty.name == "Factory" => Some(ty), _ => None,
        }).unwrap();
        let method = factory.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "stream" => Some(method), _ => None,
        }).unwrap();
        assert_eq!(method.return_type, parse_hierarchy_type("java.util.stream.Stream<T>"));
    }

    #[test]
    fn hierarchy_arguments_preserve_qualified_arrays_and_wildcard_bounds() {
        use super::*;
        let named = |name: &str| JavaType::Named {
            name: name.into(),
            args: vec![],
        };
        let expected = JavaType::Named {
            name: "root.Contract".into(),
            args: vec![
                JavaType::Array(Box::new(named("left.Value"))),
                JavaType::Named {
                    name: "right.Box".into(),
                    args: vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(
                        JavaType::Array(Box::new(named("left.Value"))),
                    ))))],
                },
                JavaType::Wildcard(Some(WildcardBound::Super(Box::new(named("right.Value"))))),
            ],
        };
        let parsed = parse_hierarchy_type(
            "root.Contract<left.Value[], right.Box<? extends left.Value[]>, ? super right.Value>",
        );
        assert_eq!(parsed, expected);
        assert_eq!(
            parse_hierarchy_type(&crate::java_type_substitution::java_type_text(&parsed)),
            expected
        );
    }

    #[test]
    fn explicit_java_lang_object_retains_its_owner_before_source_resolution() {
        use super::*;
        let expected = JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        };
        assert_eq!(parse_hierarchy_type("java.lang.Object"), expected);
        assert_eq!(
            parse_hierarchy_type("javax.custom.Object"),
            JavaType::Named {
                name: "javax.custom.Object".into(),
                args: vec![]
            },
        );
        let parsed = parse_java_source(
            "class Object {} class C { java.lang.Object item; boolean equals(java.lang.Object value) { return false; } }",
        );
        assert!(!parsed.diagnostics.has_errors());
        let members = &parsed.program.types[1].members;
        let Member::Field(field) = &members[0] else {
            panic!("missing field")
        };
        assert_eq!(field.ty, expected);
        let Member::Method(method) = &members[1] else {
            panic!("missing equals")
        };
        assert_eq!(method.params[0].ty, expected);
    }

    use super::to_snake_case_unescaped;

    #[test]
    fn snake_case_preserves_existing_separator_policy() {
        assert_eq!(to_snake_case_unescaped("URLValue"), "u_r_l_value");
        assert_eq!(to_snake_case_unescaped("already_Split"), "already_split");
        assert_eq!(
            to_snake_case_unescaped("Owner.InnerValue"),
            "owner.inner_value"
        );
        assert_eq!(to_snake_case_unescaped(" this.valueName "), "value_name");
        assert_eq!(to_snake_case_unescaped("this.this.valueName"), "value_name");
    }
}

#[cfg(test)]
mod expression_tests {
    use super::*;

    #[test]
    fn unicode_spelling_normalization_preserves_original_source_ranges() {
        let source = "class C {\n static String a = \"😀\\uuuu0041\";\n static String b = \"\\uu0042\";\n static int f() { return 3; }\n}";
        let parsed = parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let owner = &parsed.program.types[0];
        assert_eq!(&source[owner.span.start()..owner.span.end()], source);
        let Member::Field(a) = &owner.members[0] else {
            panic!("field a")
        };
        // Field spans name the variable_declarator, not its containing
        // field_declaration (parse_field_decl); retain that existing contract.
        assert_eq!(
            &source[a.span.start()..a.span.end()],
            "a = \"😀\\uuuu0041\""
        );
        assert_eq!(
            a.initializer,
            Some(Expr::Literal(Literal::String("😀A".to_string())))
        );
        let Member::Field(b) = &owner.members[1] else {
            panic!("field b")
        };
        assert_eq!(&source[b.span.start()..b.span.end()], "b = \"\\uu0042\"");
        assert_eq!(
            b.initializer,
            Some(Expr::Literal(Literal::String("B".to_string())))
        );
        let Member::Method(method) = &owner.members[2] else {
            panic!("method")
        };
        assert_eq!(
            &source[method.span.start()..method.span.end()],
            "static int f() { return 3; }"
        );
    }

    #[test]
    fn literals_retain_utf16_values_and_their_java_types() {
        for (source, expected) in [
            (r"'\ud800'", Literal::CharUtf16(0xd800)),
            (r"'\377'", Literal::Char('ÿ')),
            (r#""\udfff""#, Literal::StringUtf16(vec![0xdfff])),
            (r#""\ud83d\ude00""#, Literal::String("😀".to_string())),
            (r#""\400""#, Literal::String(" 0".to_string())),
        ] {
            let Expr::Literal(actual) = parse_expr(source) else {
                panic!("{source}")
            };
            assert_eq!(actual, expected);
            let ty = if source.starts_with('\'') {
                JavaType::Primitive(PrimitiveType::Char)
            } else {
                JavaType::String
            };
            assert_eq!(crate::types::literal_type(&actual), ty);
        }
    }

    #[test]
    fn decimal_signed_minima_require_the_direct_unary_minus_context() {
        for expression in ["-2147483648", "-2_147_483_648"] {
            assert_eq!(
                parse_expr(expression),
                Expr::Literal(Literal::Int(i32::MIN))
            );
        }
        for expression in ["-9223372036854775808L", "-9_223_372_036_854_775_808l"] {
            assert_eq!(
                parse_expr(expression),
                Expr::Literal(Literal::Long(i64::MIN))
            );
        }
        for expression in ["2147483648", "9223372036854775808L"] {
            assert!(
                matches!(parse_expr(expression), Expr::Unsupported { .. }),
                "{expression}"
            );
        }
        assert!(
            matches!(parse_expr("-(2147483648)"), Expr::Unary { expr, .. }
            if matches!(*expr, Expr::Unsupported { .. }))
        );
    }

    #[test]
    fn conditional_comments_do_not_replace_expression_operands() {
        let plain = parse_java_source(
            "class Choice { static int pick(boolean test) { return test ? 11 : 23; } }",
        );
        for expression in [
            "test /* before ? */ ? /* after ? */ 11 /* before : */ : /* after : */ 23",
            "test ? 11 : // branch description\n 23",
            "test ? // first branch\n 11 : 23",
        ] {
            let annotated = parse_java_source(&format!(
                "class Choice {{ static int pick(boolean test) {{ return {expression}; }} }}"
            ));
            assert!(!annotated.diagnostics.has_errors());
            let method_body =
                |parsed: ParsedProgram| match parsed.program.types[0].members[0].clone() {
                    Member::Method(method) => method.body.unwrap(),
                    other => panic!("{other:?}"),
                };
            assert_eq!(
                method_body(annotated),
                method_body(plain.clone()),
                "{expression}"
            );
        }
    }
}

#[cfg(test)]
mod nullable_stage0_source_name_tests {
    use super::*;

    #[test]
    fn nullable_stage0_source_nullable_name_is_not_internal_storage_constructor() {
        let parsed = parse_java_source("class Nullable<T> {} class Probe { Nullable<String> field; }");
        let owner = parsed.program.types.iter().find(|ty| ty.name == "Probe").unwrap();
        let field = owner.members.iter().find_map(|member| match member {
            Member::Field(field) => Some(field), _ => None,
        }).unwrap();
        assert_eq!(field.ty, parse_hierarchy_type("Nullable<String>"));
        assert!(matches!(field.ty, JavaType::Named { ref name, .. } if name == "Nullable"));
        let storage = crate::types::nullable_java_type(JavaType::String);
        assert_ne!(storage, field.ty);
        assert_ne!(storage, parse_hierarchy_type("Optional<String>"));
        assert_ne!(storage, parse_hierarchy_type("java.util.Optional<String>"));
        assert!(matches!(crate::types::optional_java_type(JavaType::String), JavaType::Nullable(_)));
    }
}

#[cfg(test)]
mod update_expression_tests {
    use super::*;
    fn update(op:UnaryOp,expr:Expr)->Expr {Expr::Unary{op,expr:Box::new(expr)}}
    fn cast(ty:PrimitiveType,expr:Expr)->Expr {Expr::Cast{ origin: Default::default(),ty:JavaType::Primitive(ty),expr:Box::new(expr)}}
    #[test]
    fn update_expression_postfix_cast_updates_original_place_before_conversion() {
        for (name,primitive) in [("int",PrimitiveType::Int),("double",PrimitiveType::Double),("byte",PrimitiveType::Byte)] {
            assert_eq!(parse_expr(&format!("({name}) value++")),cast(primitive,update(UnaryOp::PostInc,Expr::Var("value".into(), Default::default()))));
            assert_eq!(parse_expr(&format!("({name}) value--")),cast(primitive,update(UnaryOp::PostDec,Expr::Var("value".into(), Default::default()))));
        }
    }
    #[test]
    fn update_expression_direct_cast_chain_and_prefix_keep_order() {
        assert_eq!(parse_expr("(int) (long) value++"),cast(PrimitiveType::Int,cast(PrimitiveType::Long,update(UnaryOp::PostInc,Expr::Var("value".into(), Default::default())))));
        assert_eq!(parse_expr("(int) ++value"),cast(PrimitiveType::Int,update(UnaryOp::PreInc,Expr::Var("value".into(), Default::default()))));
        assert_eq!(parse_expr("(double) --value"),cast(PrimitiveType::Double,update(UnaryOp::PreDec,Expr::Var("value".into(), Default::default()))));
    }
    #[test]
    fn update_expression_parenthesized_cast_is_not_repaired_into_valid_lvalue() {
        assert_eq!(parse_expr("((int) value)++"),update(UnaryOp::PostInc,cast(PrimitiveType::Int,Expr::Var("value".into(), Default::default()))));
        assert_eq!(parse_expr("(int) ((long) value)++"),cast(PrimitiveType::Int,update(UnaryOp::PostInc,cast(PrimitiveType::Long,Expr::Var("value".into(), Default::default())))));
        assert_eq!(parse_expr("(int) (value++)"),cast(PrimitiveType::Int,update(UnaryOp::PostInc,Expr::Var("value".into(), Default::default()))));
    }
    #[test]
    fn update_expression_nested_index_operator_does_not_choose_outer_operator() {
        for (source,outer,inner) in [
            ("values[--index]++",UnaryOp::PostInc,UnaryOp::PreDec),
            ("values[index--]++",UnaryOp::PostInc,UnaryOp::PostDec),
            ("values[++index]--",UnaryOp::PostDec,UnaryOp::PreInc),
            ("values[index++]--",UnaryOp::PostDec,UnaryOp::PostInc),
            ("--values[index++]",UnaryOp::PreDec,UnaryOp::PostInc),
        ] {
            assert_eq!(parse_expr(source),update(outer,Expr::ArrayAccess(Box::new(Expr::Var("values".into(), Default::default())),Box::new(update(inner,Expr::Var("index".into(), Default::default()))))),"{source}");
        }
    }
    #[test]
    fn update_expression_side_effecting_field_and_array_operands_occur_once() {
        let field=parse_expr("receiver().value");
        assert_eq!(parse_expr("(int) receiver().value++"),cast(PrimitiveType::Int,update(UnaryOp::PostInc,field)));
        let array=parse_expr("array()[index--]");
        assert_eq!(parse_expr("(double) array()[index--]++"),cast(PrimitiveType::Double,update(UnaryOp::PostInc,array)));
        let Expr::Cast{expr,..}=parse_expr("(int) array()[next() - 1]++") else{panic!("cast");};
        let Expr::Unary{op:UnaryOp::PostInc,expr}=*expr else{panic!("original-place update");};
        let Expr::ArrayAccess(receiver,index)=*expr else{panic!("array place");};
        assert!(matches!(*receiver,Expr::Call{ref name,ref args,..} if name=="array" && args.is_empty()));
        assert!(matches!(*index,Expr::Binary{op:BinaryOp::Sub,ref left,ref right} if matches!(left.as_ref(),Expr::Call{name,args,..} if name=="next" && args.is_empty()) && matches!(right.as_ref(),Expr::Literal(Literal::Int(1)))));
    }
    #[test]
    fn update_expression_comments_are_not_operand_or_operator_tokens() {
        assert_eq!(parse_expr("value /* -- */ ++"),update(UnaryOp::PostInc,Expr::Var("value".into(), Default::default())));
        assert_eq!(parse_expr("++ /* -- */ value"),update(UnaryOp::PreInc,Expr::Var("value".into(), Default::default())));
        assert_eq!(parse_expr("(int) value /* -- */ ++"),cast(PrimitiveType::Int,update(UnaryOp::PostInc,Expr::Var("value".into(), Default::default()))));
    }
}

#[cfg(test)]
mod qualified_descriptor_authority_tests {
    use super::*;
    #[test]
    fn qualified_descriptor_keeps_unknown_platform_owners_in_every_type_path() {
        for name in ["java.text.ParseException", "javax.vendor.FutureType", "java.future.Unknown"] {
            assert_eq!(parse_type(name), JavaType::Named { name:name.into(), args:vec![] });
            let source=format!("class ParseException {{}} interface Callback<T,E> {{}} class Host {{ Callback<java.util.Date,{name}> value; {name}[] array; }}");
            let parsed=parse_java_source(&source);assert!(!parsed.diagnostics.has_errors());
            let host=parsed.program.types.iter().find(|t|t.name=="Host").unwrap();
            let Member::Field(field)=&host.members[0] else {panic!()};
            let JavaType::Named{args,..}=&field.ty else {panic!()};
            assert_eq!(args[1],parse_type(name));
            let Member::Field(array)=&host.members[1] else {panic!()};
            assert_eq!(array.ty,JavaType::Array(Box::new(parse_type(name))));
        }
    }
    #[test]
    fn qualified_descriptor_source_and_nested_spelling_stays_distinct_from_platform() {
        for name in ["app.ParseException","app.Outer.Inner","javax.application.Provider"] {
            assert_eq!(parse_type(name),JavaType::Named{name:name.into(),args:vec![]});
        }
        assert_eq!(parse_type("Outer.Inner"),JavaType::Named{name:"Outer.Inner".into(),args:vec![]});
    }
}


#[cfg(test)]
mod compound_parser_public_pipeline_contracts {
    use super::*;

    fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
        owner.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == name => Some(method),
            _ => None,
        }).expect("source method")
    }

    fn calls(expr: &Expr) -> Vec<String> {
        let mut calls=Vec::new();
        crate::semantic_analysis::walk_expr(expr,&mut |expr| if let Expr::Call{name,..}=expr {
            calls.push(name.clone());
        });
        calls
    }

    fn new_spans(method: &MethodDecl) -> Vec<Span> {
        let mut spans=Vec::new();
        crate::semantic_analysis::walk_block_exprs(method.body.as_ref().unwrap(),&mut |expr| {
            if let Expr::New{origin,..}=expr {spans.push(origin.source_span().expect("parser-owned original New span"));}
        });
        spans
    }

    #[test]
    fn all_compound_tokens_retain_one_target_and_rhs_in_statement_and_value_forms() {
        use crate::java_ir::CompoundAssignmentOp as Op;
        for (token,operation) in [("+=",Op::Add),("-=",Op::Sub),("*=",Op::Mul),("/=",Op::Div),
            ("%=",Op::Rem),("&=",Op::BitAnd),("|=",Op::BitOr),("^=",Op::BitXor),
            ("<<=",Op::Shl),(">>=",Op::Shr),(">>>=",Op::UShr)] {
            let source=format!("class C {{int field; C owner(){{return this;}} int rhs(){{return 1;}} void statement(){{owner().field {token} rhs();}} int value(){{return owner().field {token} rhs();}}}}");
            let parsed=parse_java_source(&source);
            assert!(!parsed.diagnostics.has_errors(),"{token}: {:?}",parsed.diagnostics);
            let owner=&parsed.program.types[0];
            let Stmt::Expr(statement)=&method(owner,"statement").body.as_ref().unwrap().statements[0] else {panic!("compound statement must retain expression operation: {token}")};
            let Stmt::Return(Some(value))=&method(owner,"value").body.as_ref().unwrap().statements[0] else {panic!("compound value: {token}")};
            for expr in [statement,value] {
                assert!(matches!(expr,Expr::Binary{op:BinaryOp::CompoundAssign(actual),left,right}
                    if *actual==operation && matches!(left.as_ref(),Expr::FieldAccess(..))
                        && matches!(right.as_ref(),Expr::Call{name,..} if name=="rhs")),"{token}: {expr:?}");
                assert_eq!(calls(expr),vec!["owner","rhs"],"{token}");
            }
        }
    }

    #[test]
    fn plain_assignment_preserves_two_distinct_receiver_evaluations() {
        let source="class C {int field; C owner(){return this;} int rhs(){return 1;} void statement(){owner().field=owner().field+rhs();} int value(){return owner().field=owner().field+rhs();}}";
        let parsed=parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let owner=&parsed.program.types[0];
        let Stmt::Assign{target,value}=&method(owner,"statement").body.as_ref().unwrap().statements[0] else {panic!("plain statement assignment")};
        assert_eq!(calls(target),vec!["owner"]);
        assert_eq!(calls(value),vec!["owner","rhs"]);
        let Stmt::Return(Some(value))=&method(owner,"value").body.as_ref().unwrap().statements[0] else {panic!("plain value assignment")};
        assert!(matches!(value,Expr::Binary{op:BinaryOp::Assign,..}));
        assert_eq!(calls(value),vec!["owner","owner","rhs"]);
    }

    #[test]
    fn public_prepare_resolve_semantic_recollects_call_indices_and_retains_original_type_and_new_origins() {
        let source="class Cell {int field;} class Probe<T> {Cell owner(Cell value){return value;} int rhs(){return 1;} int compound(Cell input){java.lang.String text=\"\"; return owner(new Cell()).field += rhs();} int plain(Cell input){java.lang.String text=\"\"; return owner(new Cell()).field=owner(new Cell()).field+rhs();}}";
        let mut parsed=parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
        let original_uses=parsed.original_syntax.type_uses().to_vec();
        assert!(!original_uses.is_empty());
        let raw_owner=parsed.program.types.iter().find(|ty|ty.name=="Probe").unwrap();
        let raw_owner_origin=raw_owner.source_names.as_ref().unwrap().original_declaration.clone();
        let raw_compound=new_spans(method(raw_owner,"compound"));
        let raw_plain=new_spans(method(raw_owner,"plain"));
        assert_eq!(raw_compound.len(),1);
        assert_eq!(raw_plain.len(),2);
        assert_ne!(raw_plain[0],raw_plain[1],"identical construction text has distinct original occurrences");
        for span in raw_compound.iter().chain(&raw_plain) {
            assert_eq!(source.get(span.start()..span.end()),Some("new Cell()"));
        }
        let bindings=crate::original_string_type_binding::bind_owned_raw_program(&mut parsed.program);
        assert!(bindings.is_empty(),"{bindings:?}");
        crate::prepare_program_after_parse(&mut parsed.program,source);
        let prepared_owner=parsed.program.types.iter().find(|ty|ty.name=="Probe").unwrap();
        assert_eq!(new_spans(method(prepared_owner,"compound")),raw_compound);
        assert_eq!(new_spans(method(prepared_owner,"plain")),raw_plain);
        let external=crate::stdlib::rust_stdlib_signature_facts();
        let resolved=crate::resolve::resolve_program_with_source_program_and_facts(
            &parsed.program,parsed.diagnostics,&parsed.program,&external);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let owner=resolved.program.types.iter().find(|ty|ty.source_names.as_ref().is_some_and(|n|n.original_declaration==raw_owner_origin)).unwrap();
        assert_eq!(owner.source_names.as_ref().unwrap().original_declaration,raw_owner_origin);
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&external);
        let replay=crate::usage::analyze_usage_with_facts(&resolved.program,&semantic.facts);
        for (name,expected_calls,expected_spans) in [
            ("compound",vec!["owner","rhs"],raw_compound),("plain",vec!["owner","owner","rhs"],raw_plain)] {
            let method=method(owner,name);
            let context=method.original_type_context.as_ref().unwrap();
            assert_eq!(context.type_uses(),original_uses.as_slice(),"raw TYPE IDs survive preparation and public resolution");
            assert_eq!(context.original_source_text(),source);
            assert!(context.parameter_at(method.span,0).is_some());
            let Stmt::VarDecl{original_span,..}=&method.body.as_ref().unwrap().statements[0] else {panic!("original local")};
            assert!(context.declaration_at(*original_span).is_some());
            assert_eq!(new_spans(method),expected_spans);
            let usage=semantic.usage.source_method_usage(owner,method).unwrap();
            let fresh=replay.source_method_usage(owner,method).unwrap();
            assert_eq!(usage.call_sites().iter().map(|site|site.name()).collect::<Vec<_>>(),expected_calls);
            assert_eq!(fresh.call_sites().iter().map(|site|site.name()).collect::<Vec<_>>(),expected_calls);
            assert_eq!(usage.constructor_call_sites().len(),expected_spans.len());
            for (index,site) in usage.call_sites().iter().enumerate() {
                assert_eq!(site.name(),expected_calls[index]);
                assert!(site.resolved().is_some(),"real selected source callable, not a guessed name");
                assert_eq!(fresh.call_sites()[index].resolved(),site.resolved());
            }
        }
        // CallSiteUse intentionally has no original source span: distinct
        // original occurrences above are proved by parser-owned New origins,
        // not a fabricated call-span receipt or text/ordinal-based authority.
    }
}

#[cfg(test)]
mod value_origin_policy_contracts {
    #[test]
    fn method_reference_simple_receivers_are_retained_only_in_jvm_policy() {
        let source="class R {java.util.function.Function<String,String> f(String prefix){return prefix::concat;}}";
        for (parsed,wanted) in [(parse_java_source(source),false),(parse_java_source_for_jvm(source),true)] {
            let mut receivers=vec![];
            crate::semantic_analysis::walk_program_exprs(&parsed.program,&mut |expr| {
                if let Expr::MethodReference {receiver,..}=expr {receivers.push(receiver.is_some());}
            });
            assert_eq!(receivers,vec![wanted]);
        }
    }
    #[test]
    fn identical_conditionals_retain_native_and_jvm_original_executable_sites() {
        let source = "class P {String a(boolean flag){return flag?\"x\":\"y\";}String b(boolean flag){return flag?\"x\":\"y\";}}";
        let conditionals = |parsed: &ParsedProgram| {
            let mut result = Vec::new();
            crate::semantic_analysis::walk_program_exprs(&parsed.program, &mut |expr| {
                if let Expr::Ternary { origin, .. } = expr {
                    result.push(origin.clone());
                }
            });
            result
        };
        let parsed_native = parse_java_source(source);
        let native = conditionals(&parsed_native);
        assert_eq!(native.len(), 2);
        assert_ne!(native[0], native[1]);
        for (origin, method) in native.iter().zip(parsed_native.program.types[0].members.iter().filter_map(|member| match member {
            Member::Method(method) => Some(method), _ => None,
        })) {
            let original=method.original_type_context.as_ref().unwrap();
            let declaration=original.named_declaration_at(method.span,"method_declaration").unwrap();
            let site=origin.original_site().expect("Native conditional retains original syntax");
            assert_eq!(site.executable_context(),&crate::original_java_authority::OriginalExecutableContext::NamedCallable(declaration.clone()));
            assert_eq!(site.original_source(),source);
            assert_eq!(origin.source_span(),Some(site.source_span()));
        }
        let mut native_names=Vec::new();
        crate::semantic_analysis::walk_program_exprs(&parsed_native.program,&mut |expr| {
            if let Expr::Var(_,origin)=expr {native_names.push(origin.clone());}
        });
        assert_eq!(native_names.len(),2);
        assert!(native_names.iter().all(|origin|origin==&Default::default()),"conditional syntax retention must not enable JVM VALUE origins");
        assert!(crate::original_java_authority::ConditionalExprOrigin::default().original_site().is_none(),"synthetic conditional has no executable authority");
        let jvm = conditionals(&parse_java_source_for_jvm(source));
        assert_eq!(jvm.len(), 2);
        assert_ne!(jvm[0], jvm[1]);
        assert!(jvm.iter().all(|origin| origin.original_site().is_some()));
        assert_ne!(jvm[0].source_span(), jvm[1].source_span());
        assert_eq!(native,jvm,"original syntax attribution is independent of execution policy");
        // Parsing a JVM source must not change the next default Native parse.
        assert_eq!(conditionals(&parse_java_source(source)), native);
    }

    use super::*;

    const SELF_REMOVE: &str =
        "class P { void run(java.util.List values) { values.removeAll(values); } }";
    fn self_remove(parsed: &ParsedProgram) -> (&Expr, &Expr) {
        let method = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) if method.name == "run" => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Expr(Expr::Call {
            receiver: Some(receiver),
            args,
            ..
        }) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("actual self removeAll call")
        };
        (receiver, &args[0])
    }

    #[test]
    fn native_self_remove_all_keeps_original_same_expression_equality() {
        let parsed = parse_java_source(SELF_REMOVE);
        assert!(!parsed.diagnostics.has_errors());
        let (receiver, argument) = self_remove(&parsed);
        // Both Native self-removeAll consumer paths use this exact equality
        // to retain one carrier/clear the original collection.
        assert_eq!(receiver, argument);
        assert_eq!(receiver.value_origin().unwrap(), &Default::default());
        assert!(!parsed.original_syntax.captures_value_origins());
        assert!(!parsed.original_syntax.field_sites().is_empty());
    }

    #[test]
    fn native_field_syntax_is_retained_without_value_origin_or_value_equality_changes() {
        let parsed = parse_java_source(SELF_REMOVE);
        let (receiver, argument) = self_remove(&parsed);
        let left = receiver.value_origin().unwrap();
        let right = argument.value_origin().unwrap();
        assert_eq!(receiver, argument);
        assert!(left.original_site().is_none() && left.source_span().is_none());
        assert!(right.original_site().is_none() && right.source_span().is_none());
        assert_ne!(left.field_selection_site(), right.field_selection_site());
        assert!(left.field_selection_site().is_some() && right.field_selection_site().is_some());
        assert!(!crate::original_java_authority::exact_expr_image(receiver, argument));
        let foreign = parse_java_source(&SELF_REMOVE.replace("class P", "class Q"));
        let mut transplanted = left.clone();
        transplanted.attach(&foreign.original_syntax);
        assert!(transplanted.field_selection_site().is_none());
        let mut changed = parsed.program.clone();
        let Member::Method(method) = &mut changed.types[0].members[0] else { panic!() };
        let Stmt::Expr(Expr::Call { args, .. }) = &mut method.body.as_mut().unwrap().statements[0] else { panic!() };
        args[0] = receiver.clone();
        assert_eq!(changed, parsed.program, "Native semantic equality remains unchanged");
        assert!(!crate::original_java_authority::exact_program_image(&changed,&parsed.program));
        assert!(parse_exact_original(SELF_REMOVE,&changed).is_none());
    }

    #[test]
    fn jvm_mentions_retain_distinct_sites_and_foreign_rebind_revokes_origin() {
        let parsed = parse_java_source_for_jvm(SELF_REMOVE);
        let (receiver, argument) = self_remove(&parsed);
        assert_ne!(receiver, argument);
        let left = receiver.value_origin().unwrap();
        let right = argument.value_origin().unwrap();
        assert_ne!(
            left.original_site().unwrap().source_span(),
            right.original_site().unwrap().source_span()
        );
        assert!(parsed.original_syntax.captures_value_origins());
        let foreign = parse_java_source_for_jvm(&SELF_REMOVE.replace("class P", "class Q"));
        let mut transplanted = left.clone();
        transplanted.attach(&foreign.original_syntax);
        assert!(transplanted.original_site().is_none());
    }

    #[test]
    fn nested_parser_modes_restore_after_return_and_unwind() {
        assert!(!CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get));
        {
            let _mode = ValueOriginMode::enter(true);
            assert!(
                !parse_java_source(SELF_REMOVE)
                    .original_syntax
                    .captures_value_origins()
            );
            assert!(CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get));
            let failure = std::panic::catch_unwind(|| {
                let _nested = ValueOriginMode::enter(false);
                panic!("deliberate parser policy unwind");
            });
            assert!(failure.is_err());
            assert!(CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get));
        }
        assert!(!CAPTURE_JVM_VALUE_ORIGINS.with(std::cell::Cell::get));
        assert!(
            !parse_java_source(SELF_REMOVE)
                .original_syntax
                .captures_value_origins()
        );
    }

    #[test]
    fn raw_body_type_census_uses_originating_index_policy() {
        let source = "class P { Object value; { String copy = (String) value; value = copy; } Object run() { return this.value; } }";
        for parsed in [parse_java_source(source), parse_java_source_for_jvm(source)] {
            assert!(!parsed.diagnostics.has_errors());
            let owner = &parsed.program.types[0];
            let initializer = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::InstanceInitializer(initializer) => Some(initializer),
                    _ => None,
                })
                .unwrap();
            let span = initializer.span();
            let syntax =
                original_initializer_syntax(&parsed.original_syntax, (span.start(), span.end()))
                    .unwrap();
            assert_eq!(&syntax.body, initializer.body());
            assert!(!syntax.expressions.is_empty());
            let method = owner
                .members
                .iter()
                .find_map(|member| match member {
                    Member::Method(method) if method.name == "run" => Some(method),
                    _ => None,
                })
                .unwrap();
            let (_, syntax) = original_callable_body_syntax(
                &parsed.original_syntax,
                (method.span.start(), method.span.end()),
                "method_declaration",
            )
            .unwrap();
            assert_eq!(&syntax.body, method.body.as_ref().unwrap());
        }
    }

    #[test]
    fn exact_raw_policy_selection_does_not_launder_changed_body() {
        for parsed in [
            parse_java_source(SELF_REMOVE),
            parse_java_source_for_jvm(SELF_REMOVE),
        ] {
            let matched = parse_exact_original(SELF_REMOVE, &parsed.program).unwrap();
            assert_eq!(
                matched.original_syntax.captures_value_origins(),
                parsed.original_syntax.captures_value_origins()
            );
            let mut changed = parsed.program.clone();
            let method = changed.types[0]
                .members
                .iter_mut()
                .find_map(|member| match member {
                    Member::Method(method) => Some(method),
                    _ => None,
                })
                .unwrap();
            method.body.as_mut().unwrap().statements.clear();
            assert!(parse_exact_original(SELF_REMOVE, &changed).is_none());
        }
    }
}
