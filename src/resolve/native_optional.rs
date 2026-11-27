//! Canonical platform Optional owners while compilation-unit imports still exist.
//! Type occurrences and proven type receivers are qualified; bound value names
//! and source declarations retain their identity.
use crate::java_ir::*;
use std::collections::{HashMap, HashSet};
#[derive(Clone)]
struct ParentOwner {
    written: String,
    imported: Option<String>,
}
type SourceFields = (HashSet<String>, Vec<ParentOwner>, HashSet<String>);
const NAMES: [&str; 4] = ["Optional", "OptionalInt", "OptionalLong", "OptionalDouble"];

pub(crate) fn normalize_units(programs: &mut [&mut Program]) {crate::original_java_authority::normalize_initializer_optional(programs);}
pub(crate) fn normalize_units_implementation(programs: &mut [&mut Program]) {
    let mut sources = HashSet::new();
    let mut field_index: HashMap<String, SourceFields> = HashMap::new();
    fn collect(
        ty: &TypeDecl,
        package: &str,
        sources: &mut HashSet<String>,
        fields: &mut HashMap<String, SourceFields>,
        imports: &[ImportDecl],
    ) {
        let canonical = ty
            .source_names
            .as_ref()
            .map(|n| n.canonical.clone())
            .unwrap_or_else(|| {
                if package.is_empty() || ty.name.contains('.') {
                    ty.name.clone()
                } else {
                    format!("{package}.{}", ty.name)
                }
            });
        sources.insert(canonical.clone());
        let names = ty
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Field(f) => Some(f.name.clone()),
                _ => None,
            })
            .collect();
        let parents = ty
            .extends
            .iter()
            .chain(&ty.implements)
            .filter_map(|edge| {
                let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(edge) else {
                    return None;
                };
                let imported = imports
                    .iter()
                    .find(|i| {
                        !i.is_static
                            && !i.is_wildcard
                            && i.path.rsplit('.').next() == Some(name.as_str())
                    })
                    .map(|i| i.path.clone());
                Some(ParentOwner {
                    written: name,
                    imported,
                })
            })
            .collect();
        let static_names = ty
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Field(f) if f.modifiers.contains(&Modifier::Static) => Some(f.name.clone()),
                _ => None,
            })
            .collect();
        fields.insert(canonical.clone(), (names, parents, static_names));
        for member in &ty.members {
            if let Member::Type(child) = member {
                collect(child, &canonical, sources, fields, imports);
            }
        }
    }
    for program in programs.iter() {
        for ty in &program.types {
            collect(
                ty,
                program.package.as_deref().unwrap_or(""),
                &mut sources,
                &mut field_index,
                &program.imports,
            );
        }
    }
    for program in programs.iter_mut() {
        normalize(program, &sources, &field_index);
    }
}

fn normalize(
    program: &mut Program,
    sources: &HashSet<String>,
    field_index: &HashMap<String, SourceFields>,
) {
    let mut imports: HashMap<String, Option<String>> = HashMap::new();
    let mut wildcards = Vec::new();
    let mut imported_values = HashSet::new();
    for import in &program.imports {
        if import.is_static {
            if import.is_wildcard {
                let owner = import.path.trim_end_matches(".*");
                if let Some((_, parents, names)) = field_index.get(owner) {
                    imported_values.extend(names.iter().cloned());
                    if !parents.is_empty() {
                        imported_values.extend(NAMES.iter().map(|n| n.to_string()));
                    }
                } else {
                    imported_values.extend(NAMES.iter().map(|n| n.to_string()));
                }
            } else if let Some((owner, name)) = import.path.rsplit_once('.') {
                if sources.contains(&import.path) {
                    imports.insert(name.into(), Some(import.path.clone()));
                } else if field_index
                    .get(owner)
                    .is_none_or(|(_, parents, names)| !parents.is_empty() || names.contains(name))
                {
                    imported_values.insert(name.into());
                }
            }
            continue;
        }
        if import.is_wildcard {
            wildcards.push(import.path.trim_end_matches(".*").to_string());
        } else if let Some((_, simple)) = import.path.rsplit_once('.') {
            imports
                .entry(simple.into())
                .and_modify(|old| {
                    if old.as_deref() != Some(&import.path) {
                        *old = None;
                    }
                })
                .or_insert_with(|| Some(import.path.clone()));
        }
    }
    let mut walker = Walker {
        package: program.package.clone().unwrap_or_default(),
        sources,
        field_index,
        owner: String::new(),
        values: imported_values,
        imports,
        wildcards,
        blocked: HashSet::new(),
    };
    for ty in &program.types {
        walker
            .blocked
            .insert(ty.name.rsplit('.').next().unwrap_or(&ty.name).into());
    }
    for ty in &mut program.types {
        walker.declaration(ty);
    }
}

#[derive(Clone)]
struct Walker<'a> {
    package: String,
    sources: &'a HashSet<String>,
    field_index: &'a HashMap<String, SourceFields>,
    owner: String,
    values: HashSet<String>,
    imports: HashMap<String, Option<String>>,
    wildcards: Vec<String>,
    blocked: HashSet<String>,
}
impl Walker<'_> {
    fn inherited_values(&mut self, owner: &str, seen: &mut HashSet<String>) {
        if !seen.insert(owner.into()) {
            return;
        }
        let Some((names, parents, _)) = self.field_index.get(owner).cloned() else {
            return;
        };
        self.values.extend(names.iter().cloned());
        for parent in &parents {
            if parent.written == "Object" || parent.written == "java.lang.Object" {
                continue;
            }
            let candidates =
                self.source_owner_candidates(&parent.written, parent.imported.as_deref(), owner);
            if let Some(selected) = candidates
                .iter()
                .find(|p| self.field_index.contains_key(p.as_str()))
            {
                self.inherited_values(selected, seen);
            } else {
                self.values.extend(NAMES.iter().map(|n| n.to_string()));
            }
        }
    }
    fn pattern_values(expr: &Expr, positive: bool) -> HashSet<String> {
        match expr {
            Expr::InstanceOf {
                binding: Some(name),
                ..
            } if positive => HashSet::from([name.clone()]),
            Expr::Unary {
                op: UnaryOp::Not,
                expr,
            } => Self::pattern_values(expr, !positive),
            Expr::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                left,
                right,
            } => {
                let mut a = Self::pattern_values(left, positive);
                let b = Self::pattern_values(right, positive);
                if (*op == BinaryOp::And) == positive {
                    a.extend(b);
                } else {
                    a.retain(|name| b.contains(name));
                }
                a
            }
            _ => HashSet::new(),
        }
    }
    fn source_owner_candidates(
        &self,
        name: &str,
        imported: Option<&str>,
        owner: &str,
    ) -> Vec<String> {
        if name.contains('.') && self.field_index.contains_key(name) {
            return vec![name.into()];
        }
        let mut lexical = Vec::new();
        let mut packages = Vec::new();
        let mut prefix = Some(owner);
        while let Some(scope) = prefix {
            if !scope.is_empty() {
                if self.field_index.contains_key(scope) {
                    lexical.push(format!("{scope}.{name}"));
                } else {
                    packages.push(format!("{scope}.{name}"));
                }
            }
            prefix = scope.rsplit_once('.').map(|(p, _)| p);
        }
        if let Some(imported) = imported {
            lexical.push(imported.into());
        }
        lexical.extend(packages);
        if !self.package.is_empty() {
            lexical.push(format!("{}.{name}", self.package));
        }
        lexical.push(name.into());
        lexical
    }
    fn created_owner(&self, ty: &JavaType) -> Option<String> {
        let JavaType::Named { name, .. } = ty else {
            return None;
        };
        self.source_owner_candidates(
            name,
            self.imports.get(name).and_then(|o| o.as_deref()),
            &self.owner,
        )
        .into_iter()
        .find(|name| self.field_index.contains_key(name))
    }
    fn selected(&self, written: &str) -> Option<String> {
        if written.contains('.') {
            return written
                .strip_prefix("java.util.")
                .filter(|n| NAMES.contains(n))
                .filter(|_| !self.sources.contains(written))
                .map(|_| written.into());
        }
        if !NAMES.contains(&written) || self.blocked.contains(written) {
            return None;
        }
        let native = format!("java.util.{written}");
        if let Some(owner) = self.imports.get(written) {
            return owner.as_ref().filter(|o| **o == native).cloned();
        }
        let package_owner = if self.package.is_empty() {
            written.into()
        } else {
            format!("{}.{written}", self.package)
        };
        if self.sources.contains(&package_owner) {
            return None;
        }
        if self.package == "java.util" {
            return Some(native);
        }
        // These platform packages are known not to export any of the four
        // Optional names. Unknown wildcard owners remain unresolved.
        const NON_EXPORTERS: [&str; 7] = [
            "java.lang",
            "java.util.function",
            "java.util.stream",
            "java.io",
            "java.math",
            "java.nio",
            "java.util.concurrent",
        ];
        if self.wildcards.iter().any(|p| p == "java.util")
            && self
                .wildcards
                .iter()
                .all(|p| p == "java.util" || NON_EXPORTERS.contains(&p.as_str()))
        {
            return Some(native);
        }
        None
    }
    fn ty(&self, ty: &mut JavaType) {
        match ty {
            JavaType::Named { name, args } => {
                if let Some(native) = self.selected(name) {
                    *name = native;
                }
                for arg in args {
                    self.ty(arg);
                }
            }
            JavaType::Nullable(inner) | JavaType::Array(inner) => self.ty(inner),
            JavaType::Intersection(bounds) => {
                for bound in bounds {
                    self.ty(bound);
                }
            }
            JavaType::Wildcard(Some(
                WildcardBound::Extends(inner) | WildcardBound::Super(inner),
            )) => self.ty(inner),
            _ => {}
        }
    }
    fn bounds(&self, bounds: &mut [Option<JavaType>]) {
        for bound in bounds.iter_mut().flatten() {
            self.ty(bound);
        }
    }
    fn members(&self, members: &mut [Member]) {
        let mut scope = self.clone();
        for member in members.iter() {
            if let Member::Field(field) = member {
                scope.values.insert(field.name.clone());
            }
            if let Member::Type(ty) = member {
                scope
                    .blocked
                    .insert(ty.name.rsplit('.').next().unwrap_or(&ty.name).into());
            }
        }
        for member in members {
            match member {
                Member::Type(ty) => scope.declaration(ty),
                Member::Field(field) => {
                    scope.ty(&mut field.ty);
                    if let Some(expr) = &mut field.initializer {
                        scope.expr(expr);
                    }
                }
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                    let mut inner = scope.clone();
                    inner.blocked.extend(method.type_params.iter().cloned());
                    inner.bounds(&mut method.type_param_bounds);
                    inner.ty(&mut method.return_type);
                    for param in &mut method.params {
                        inner.ty(&mut param.ty);
                        inner.values.insert(param.name.clone());
                        inner.values.insert(param.source_name.clone());
                    }
                    for thrown in &mut method.throws {
                        inner.ty(thrown);
                    }
                    if let Some(body) = &mut method.body {
                        inner.block(body);
                    }
                }
                Member::Constructor(ctor) => {
                    let mut inner = scope.clone();
                    inner.blocked.extend(ctor.type_params.iter().cloned());
                    inner.bounds(&mut ctor.type_param_bounds);
                    for param in &mut ctor.params {
                        inner.ty(&mut param.ty);
                        inner.values.insert(param.name.clone());
                        inner.values.insert(param.source_name.clone());
                    }
                    for thrown in &mut ctor.throws {
                        inner.ty(thrown);
                    }
                    if let Some(body) = &mut ctor.body {
                        inner.block(body);
                    }
                }
                Member::Unsupported { .. } => {}
            }
        }
    }
    fn declaration(&self, ty: &mut TypeDecl) {
        let mut scope = self.clone();
        scope.owner = ty
            .source_names
            .as_ref()
            .map(|n| n.canonical.clone())
            .unwrap_or_else(|| {
                if ty.name.contains('.') {
                    ty.name.clone()
                } else if !self.owner.is_empty() {
                    format!("{}.{}", self.owner, ty.name)
                } else if !self.package.is_empty() {
                    format!("{}.{}", self.package, ty.name)
                } else {
                    ty.name.clone()
                }
            });
        scope.inherited_values(&scope.owner.clone(), &mut HashSet::new());
        scope
            .blocked
            .insert(ty.name.rsplit('.').next().unwrap_or(&ty.name).into());
        scope.blocked.extend(ty.type_params.iter().cloned());
        for member in &ty.members {
            if let Member::Type(child) = member {
                scope
                    .blocked
                    .insert(child.name.rsplit('.').next().unwrap_or(&child.name).into());
            }
        }
        for member in &ty.members {
            if let Member::Field(field) = member {
                scope.values.insert(field.name.clone());
            }
        }
        scope.bounds(&mut ty.type_param_bounds);
        for edge in ty.extends.iter_mut().chain(&mut ty.implements) {
            let mut tree = crate::parser::parse_hierarchy_type(edge);
            let original = tree.clone();
            scope.ty(&mut tree);
            if tree != original {
                *edge = crate::java_type_substitution::java_type_text(&tree);
            }
        }
        scope.members(&mut ty.members);
        for init in &mut ty.static_init_blocks {
            scope.block(&mut init.block);
        }
    }
    fn statements(&mut self, stmts: &mut [Stmt]) {
        for stmt in stmts {
            if let Stmt::LocalType(ty) = stmt {
                self.blocked
                    .insert(ty.name.rsplit('.').next().unwrap_or(&ty.name).into());
            }
            self.stmt(stmt);
            if let Stmt::If { condition, .. }
            | Stmt::While { condition, .. }
            | Stmt::DoWhile { condition, .. } = stmt
            {
                self.values.extend(Self::pattern_values(condition, true));
                self.values.extend(Self::pattern_values(condition, false));
            }
        }
    }
    fn block(&self, block: &mut Block) {
        self.clone().statements(&mut block.statements);
    }
    fn stmt(&mut self, stmt: &mut Stmt) {
        match stmt {
            Stmt::VarDecl {
                ty,
                initializer,
                name,
                source_name,
                ..
            } => {
                self.values.insert(name.clone());
                self.values.insert(source_name.clone());
                self.ty(ty);
                if let Some(expr) = initializer {
                    self.expr(expr);
                }
            }
            Stmt::Assign { target, value } => {
                self.expr(target);
                self.expr(value);
            }
            Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::Return(Some(expr)) => self.expr(expr),
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                self.expr(condition);
                let mut then_scope = self.clone();
                then_scope
                    .values
                    .extend(Self::pattern_values(condition, true));
                then_scope.block(then_block);
                if let Some(body) = else_block {
                    let mut else_scope = self.clone();
                    else_scope
                        .values
                        .extend(Self::pattern_values(condition, false));
                    else_scope.block(body);
                }
            }
            Stmt::While {
                condition, body, ..
            } => {
                self.expr(condition);
                let mut inner = self.clone();
                inner.values.extend(Self::pattern_values(condition, true));
                inner.block(body);
            }
            Stmt::DoWhile {
                condition, body, ..
            } => {
                self.block(body);
                self.expr(condition);
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                let mut scope = self.clone();
                scope.statements(init);
                if let Some(expr) = condition {
                    scope.expr(expr);
                    scope.values.extend(Self::pattern_values(expr, true));
                }
                for expr in update {
                    scope.expr(expr);
                }
                scope.block(body);
            }
            Stmt::EnhancedFor {
                var_type,
                iterable,
                body,
                var_name,
                source_var_name,
                ..
            } => {
                self.ty(var_type);
                self.expr(iterable);
                let mut inner = self.clone();
                inner.values.insert(var_name.clone());
                inner.values.insert(source_var_name.clone());
                inner.block(body);
            }
            Stmt::Switch { selector, cases } => {
                self.expr(selector);
                let mut scope = self.clone();
                for case in cases {
                    for label in &mut case.labels {
                        if let SwitchLabel::Expr(expr) = label {
                            scope.expr(expr);
                        }
                    }
                    scope.statements(&mut case.statements);
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                let mut scope = self.clone();
                scope.statements(resources);
                scope.block(body);
                for catch in catches {
                    for ty in &mut catch.types {
                        self.ty(ty);
                    }
                    let mut inner = self.clone();
                    inner.values.insert(catch.name.clone());
                    inner.values.insert(catch.source_name.clone());
                    inner.block(&mut catch.body);
                }
                if let Some(body) = finally_block {
                    self.block(body);
                }
            }
            Stmt::LocalType(ty) => self.declaration(ty),
            Stmt::ConstructorInvocation { args, .. } => {
                for arg in args {
                    self.expr(arg);
                }
            }
            Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => self.block(body),
            Stmt::Return(None) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
        }
    }
    fn expr(&self, expr: &mut Expr) {
        match expr {
            Expr::FieldAccess(expr, _, _) | Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                left,
                right,
            } => {
                self.expr(left);
                let mut scope = self.clone();
                scope
                    .values
                    .extend(Self::pattern_values(left, *op == BinaryOp::And));
                scope.expr(right);
            }
            Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::ArrayCreation {
                element_type,
                dimensions,
                initializer,
            } => {
                self.ty(element_type);
                for expr in dimensions {
                    self.expr(expr);
                }
                if let Some(values) = initializer {
                    for expr in values {
                        self.expr(expr);
                    }
                }
            }
            Expr::ArrayInitializer(values) => {
                for expr in values {
                    self.expr(expr);
                }
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.expr(condition);
                let mut a = self.clone();
                a.values.extend(Self::pattern_values(condition, true));
                a.expr(then_expr);
                let mut b = self.clone();
                b.values.extend(Self::pattern_values(condition, false));
                b.expr(else_expr);
            }
            Expr::Switch { selector, cases } => {
                self.expr(selector);
                for case in cases {
                    for label in &mut case.labels {
                        if let SwitchLabel::Expr(expr) = label {
                            self.expr(expr);
                        }
                    }
                    self.expr(&mut case.value);
                }
            }
            Expr::Call {
                receiver,
                type_args,
                args,
                ..
            } => {
                for ty in type_args {
                    self.ty(ty);
                }
                if let Some(expr) = receiver {
                    if let Expr::Var(name, _) = expr.as_mut() {
                        if !self.values.contains(name) {
                            if let Some(owner) = self.selected(name) {
                                *name = owner;
                            }
                        }
                    }
                    self.expr(expr);
                }
                for expr in args {
                    self.expr(expr);
                }
            }
            Expr::New {
                ty,
                qualifier,
                args,
                body,
                ..
            } => {
                self.ty(ty);
                if let Some(expr) = qualifier {
                    self.expr(expr);
                }
                for expr in args {
                    self.expr(expr);
                }
                if let Some(members) = body {
                    let mut scope = self.clone();
                    if let Some(owner) = self.created_owner(ty) {
                        scope.inherited_values(&owner, &mut HashSet::new());
                    } else if !matches!(ty, JavaType::Named { name, .. } if name == "Object" || name == "java.lang.Object")
                    {
                        scope.values.extend(NAMES.iter().map(|n| n.to_string()));
                    }
                    scope.members(members);
                }
            }
            Expr::Cast { ty, expr, .. } | Expr::InstanceOf { ty, expr, .. } => {
                self.ty(ty);
                self.expr(expr);
            }
            Expr::Lambda { params, body, ..} => {
                let mut scope = self.clone();
                for param in params {
                    if let Some(ty) = &mut param.ty {
                        scope.ty(ty);
                    }
                    scope.values.insert(param.name.clone());
                    scope.values.insert(param.source_name.clone());
                }
                match body {
                    LambdaBody::Expr(expr) => scope.expr(expr),
                    LambdaBody::Block(body) => scope.block(body),
                }
            }
            Expr::MethodReference {
                target, receiver, ..
            } => {
                if !self.values.contains(target) {
                    if let Some(owner) = self.selected(target) {
                        if let Some(expr) = receiver {
                            if matches!(expr.as_ref(), Expr::Var(name, _) if name == target) {
                                **expr = Expr::Var(owner.clone(), expr.value_origin().cloned().unwrap_or_default());
                            }
                        }
                        *target = owner;
                    }
                }
                if let Some(expr) = receiver {
                    self.expr(expr);
                }
            }
            Expr::ClassLiteral(ty, _) => self.ty(ty),
            Expr::Literal(_)
            | Expr::Var(_, _)
            | Expr::This
            | Expr::Super
            | Expr::Raw(_)
            | Expr::Unsupported { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn field<'a>(owner: &'a TypeDecl, name: &str) -> &'a JavaType {
        &owner
            .members
            .iter()
            .find_map(|m| match m {
                Member::Field(f) if f.name == name => Some(f),
                _ => None,
            })
            .unwrap()
            .ty
    }
    fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
        owner
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(f) if f.name == name => Some(f),
                _ => None,
            })
            .unwrap()
    }
    #[test]
    fn nullable_phase1_optional_owners_are_selected_per_original_unit() {
        let mut native = crate::parser::parse_java_source(
            "package app; import java.util.Optional; class Native { Optional<String> value; }",
        )
        .program;
        let mut source = crate::parser::parse_java_source(
            "package q; class Optional<T> {} class Source { Optional<String> value; }",
        )
        .program;
        normalize_units(&mut [&mut native, &mut source]);
        assert_eq!(
            field(&native.types[0], "value"),
            &crate::parser::parse_hierarchy_type("java.util.Optional<String>")
        );
        assert_eq!(
            field(&source.types[1], "value"),
            &crate::parser::parse_hierarchy_type("Optional<String>")
        );
        let saved = native.clone();
        normalize_units(&mut [&mut native]);
        assert_eq!(native, saved);
    }
    #[test]
    fn nullable_phase1_optional_owners_preserve_lexical_binders_and_nested_sources() {
        let mut program = crate::parser::parse_java_source(r#"
            import java.util.Optional;
            import java.util.OptionalInt;
            class Outer {
                static class Optional<T> {}
                Optional<String> source;
                java.util.Optional<String> platform;
                <OptionalInt> OptionalInt keep(OptionalInt value) { return value; }
                <OptionalInt> java.util.OptionalInt explicit() { return java.util.OptionalInt.empty(); }
            }
        "#).program;
        normalize_units(&mut [&mut program]);
        let owner = &program.types[0];
        assert_eq!(
            field(owner, "source"),
            &crate::parser::parse_hierarchy_type("Optional<String>")
        );
        assert_eq!(
            field(owner, "platform"),
            &crate::parser::parse_hierarchy_type("java.util.Optional<String>")
        );
        assert_eq!(
            method(owner, "keep").return_type,
            crate::parser::parse_hierarchy_type("OptionalInt")
        );
        assert_eq!(
            method(owner, "keep").params[0].ty,
            crate::parser::parse_hierarchy_type("OptionalInt")
        );
        assert_eq!(
            method(owner, "explicit").return_type,
            crate::parser::parse_hierarchy_type("java.util.OptionalInt")
        );
    }
    #[test]
    fn nullable_phase1_optional_local_class_scope_expires_and_anonymous_binder_is_kept() {
        let mut program = crate::parser::parse_java_source(r#"
            import java.util.Optional;
            import java.util.OptionalInt;
            class Probe {
                void run() {
                    { class Optional<T> {} Optional<String> local = null; }
                    Optional<String> platform = null;
                    Object observer = new Object() { <OptionalInt> OptionalInt keep(OptionalInt value) { return value; } };
                }
            }
        "#).program;
        normalize_units(&mut [&mut program]);
        let body = method(&program.types[0], "run").body.as_ref().unwrap();
        let Stmt::Block(inner) = &body.statements[0] else {
            panic!("nested block");
        };
        let Stmt::VarDecl { ty: local, .. } = &inner.statements[1] else {
            panic!("local");
        };
        assert_eq!(
            local,
            &crate::parser::parse_hierarchy_type("Optional<String>")
        );
        let Stmt::VarDecl { ty: platform, .. } = &body.statements[1] else {
            panic!("platform");
        };
        assert_eq!(
            platform,
            &crate::parser::parse_hierarchy_type("java.util.Optional<String>")
        );
        let Stmt::VarDecl {
            initializer:
                Some(Expr::New {
                    body: Some(members),
                    ..
                }),
            ..
        } = &body.statements[2]
        else {
            panic!("anonymous");
        };
        let Member::Method(keep) = &members[0] else {
            panic!("keep");
        };
        assert_eq!(
            keep.return_type,
            crate::parser::parse_hierarchy_type("OptionalInt")
        );
    }
    #[test]
    fn nullable_phase1_optional_wildcards_raw_and_value_names_do_not_forge_type_receivers() {
        let mut program = crate::parser::parse_java_source(
            r#"
            import java.util.*;
            import java.util.function.*;
            class Probe {
                Optional raw;
                java.util.List<? extends Optional<String>> values;
                OptionalLong primitive;
                void run(Object Optional) { Optional.toString(); }
            }
        "#,
        )
        .program;
        normalize_units(&mut [&mut program]);
        let owner = &program.types[0];
        assert_eq!(
            field(owner, "raw"),
            &crate::parser::parse_hierarchy_type("java.util.Optional")
        );
        assert_eq!(
            field(owner, "primitive"),
            &crate::parser::parse_hierarchy_type("java.util.OptionalLong")
        );
        assert_eq!(
            field(owner, "values"),
            &crate::parser::parse_hierarchy_type(
                "java.util.List<? extends java.util.Optional<String>>"
            )
        );
        let Stmt::Expr(Expr::Call {
            receiver: Some(receiver),
            ..
        }) = &method(owner, "run").body.as_ref().unwrap().statements[0]
        else {
            panic!("value call");
        };
        assert_eq!(receiver.as_ref(), &Expr::Var("Optional".into(), Default::default()));
    }
}

#[cfg(test)]
mod canonical_symbol_tests {
    use super::*;
    #[test]
    fn nullable_phase1_canonical_symbol_context_never_reinfers_merged_imports() {
        let mut native = crate::parser::parse_java_source("package app; import java.util.Optional; class Native { Optional<String> result() { return Optional.empty(); } }").program;
        let mut foreign = crate::parser::parse_java_source("package q; class Optional<T> {} class Foreign { Optional<String> result() { return null; } }").program;
        normalize_units(&mut [&mut native, &mut foreign]);
        let mut merged = native.clone();
        merged.types.extend(foreign.types);
        let symbols = crate::resolve::source_symbols_from_canonical_program(&merged);
        let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
            &native,
            crate::diagnostics::DiagnosticBag::new(),
            &symbols,
            &crate::facts::FactSet::default(),
        );
        let method = resolved.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            method.return_type,
            crate::parser::parse_hierarchy_type("java.util.Optional<String>")
        );
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            resolved: Some(call),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("selected native factory");
        };
        assert_eq!(receiver.as_ref(), &Expr::Var("java.util.Optional".into(), Default::default()));
        assert_eq!(call.declaring_type, "java.util.Optional");
        // The foreign original unit did not import Optional. Canonical-only
        // resolution must not borrow the Native compilation unit's imports.
        let resolved = crate::resolve::resolve_program_with_source_symbols_and_facts(
            &merged,
            crate::diagnostics::DiagnosticBag::new(),
            &symbols,
            &crate::facts::FactSet::default(),
        );
        let owner = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Foreign")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        assert!(
            !matches!(&method.return_type, JavaType::Named { name, .. } if name == "java.util.Optional")
        );
    }
}

#[cfg(test)]
mod value_shadow_tests {
    use super::*;
    fn returned_receiver(method: &MethodDecl) -> &Expr {
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("returned call");
        };
        receiver
    }
    fn method<'a>(owner: &'a TypeDecl, name: &str) -> &'a MethodDecl {
        owner
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) if m.name == name => Some(m),
                _ => None,
            })
            .unwrap()
    }
    #[test]
    fn nullable_phase1_optional_static_import_is_a_value_shadow() {
        for import in ["p.Constants.Optional", "p.Constants.*"] {
            let mut program = crate::parser::parse_java_source(&format!("package p; import java.util.Optional; import static {import}; class Action {{ Object empty() {{ return null; }} }} class Constants {{ static Action Optional; }} class Host {{ Optional<String> type; Object run() {{ return Optional.empty(); }} }}")).program;
            normalize_units(&mut [&mut program]);
            let owner = program.types.iter().find(|t| t.name == "Host").unwrap();
            assert_eq!(
                returned_receiver(method(owner, "run")),
                &Expr::Var("Optional".into(), Default::default())
            );
            let Member::Field(field) = &owner.members[0] else {
                panic!("type");
            };
            assert_eq!(
                field.ty,
                crate::parser::parse_hierarchy_type("java.util.Optional<String>")
            );
        }
    }
    #[test]
    fn nullable_phase1_optional_inherited_anonymous_and_pattern_values_keep_their_receivers() {
        let mut default = crate::parser::parse_java_source("class Parent {}").program;
        let mut program = crate::parser::parse_java_source(r#"
            package p; import java.util.Optional;
            class Action { Object empty() { return null; } }
            class Parent { Action Optional; }
            class Host extends Parent {
                Object inherited() { return Optional.empty(); }
                Object anonymous() { return new Parent() { Object run() { return Optional.empty(); } }; }
            }
            class PatternHost {
                Object pattern(Object value) { if (value instanceof Action Optional) return Optional.empty(); return null; }
            }
        "#).program;
        normalize_units(&mut [&mut default, &mut program]);
        let owner = program.types.iter().find(|ty| ty.name == "Host").unwrap();
        assert_eq!(
            returned_receiver(method(owner, "inherited")),
            &Expr::Var("Optional".into(), Default::default())
        );
        let Stmt::Return(Some(Expr::New {
            body: Some(members),
            ..
        })) = &method(owner, "anonymous").body.as_ref().unwrap().statements[0]
        else {
            panic!("anonymous");
        };
        let Member::Method(run) = &members[0] else {
            panic!("run");
        };
        assert_eq!(returned_receiver(run), &Expr::Var("Optional".into(), Default::default()));
        let pattern_owner = program
            .types
            .iter()
            .find(|ty| ty.name == "PatternHost")
            .unwrap();
        let Stmt::If { then_block, .. } = &method(pattern_owner, "pattern")
            .body
            .as_ref()
            .unwrap()
            .statements[0]
        else {
            panic!("pattern if");
        };
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            ..
        })) = &then_block.statements[0]
        else {
            panic!("pattern receiver");
        };
        assert_eq!(receiver.as_ref(), &Expr::Var("Optional".into(), Default::default()));
    }
}

#[cfg(test)]
mod lexical_import_order_tests {
    use super::*;
    #[test]
    fn nullable_phase1_lexical_parent_field_wins_over_same_named_import() {
        let mut imported =
            crate::parser::parse_java_source("package q; public class Parent {}").program;
        let mut program = crate::parser::parse_java_source(r#"
            package p; import q.Parent; import java.util.Optional;
            class Action { Object empty() { return null; } }
            class Host {
                class Parent { Action Optional; }
                class Child extends Parent { Object run() { return Optional.empty(); } }
                Object anonymous() { return new Parent() { Object run() { return Optional.empty(); } }; }
            }
        "#).program;
        normalize_units(&mut [&mut imported, &mut program]);
        let host = program.types.iter().find(|t| t.name == "Host").unwrap();
        let child = host
            .members
            .iter()
            .find_map(|m| match m {
                Member::Type(t) if t.name == "Child" => Some(t),
                _ => None,
            })
            .unwrap();
        let method = child
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) => Some(m),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("inherited call");
        };
        assert_eq!(receiver.as_ref(), &Expr::Var("Optional".into(), Default::default()));
        let method = host
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) if m.name == "anonymous" => Some(m),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::New {
            body: Some(members),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("anonymous");
        };
        let Member::Method(method) = &members[0] else {
            panic!("method");
        };
        let Stmt::Return(Some(Expr::Call {
            receiver: Some(receiver),
            ..
        })) = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("anonymous call");
        };
        assert_eq!(receiver.as_ref(), &Expr::Var("Optional".into(), Default::default()));
    }
}
