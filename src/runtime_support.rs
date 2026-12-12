//! Support-only requirements of committed Rust IR. These are not Java facts,
//! conversion admission, source-emission authority, or representation proofs.
use std::collections::BTreeSet;
use std::sync::Arc;
use crate::rust_ir::{RustExpr, RustFile, RustItem, RustStmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RuntimeNeed { ErasedSequenceFactories, ErasedObjectCore, NativeCharacterCase, NativeCharacterClassification, NativeTextFacades, NativeStreams, NativeBitSetStreams, NativeProperties, NativeProcess, NativeStringListEquals, NativeDecimalSymbols, NativeFormatterLocale, NativeConsumer, NativeRunnable, NativeStringIntegerMapCollector, NativeCheckedHashMap, NativeCheckedTreeMap, NativeCheckedReferenceSort, NativeCheckedMapKeyTree, NativeCheckedComparable, NativeMethodReflection, NativeCloseable, NativeIteratorObject, NativeListView, NativeCollectionView, SyncPrimitiveArrayCopy, NativeMathRandom, NativeCollectionsArrayAdd }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RuntimeNeeds(BTreeSet<RuntimeNeed>, Option<FrameIdentity>);
impl RuntimeNeeds {
    pub(crate) fn one(need: RuntimeNeed) -> Self { Self([need].into_iter().collect(), None) }
    pub(crate) fn contains(&self, need: RuntimeNeed) -> bool { self.0.contains(&need) }
    pub(crate) fn is_empty(&self) -> bool { self.0.is_empty() }
    pub(crate) fn dependency_closure(mut self) -> Self {
        // Finite static recipes; support construction never lowers source Java.
        loop {
            let before = self.0.len();
            if self.contains(RuntimeNeed::NativeBitSetStreams) {
                self.0.insert(RuntimeNeed::NativeTextFacades);
                self.0.insert(RuntimeNeed::NativeStreams);
            }
            if self.contains(RuntimeNeed::NativeFormatterLocale) {
                self.0.insert(RuntimeNeed::NativeProcess);
            }
            if self.contains(RuntimeNeed::NativeCheckedMapKeyTree) {
                self.0.insert(RuntimeNeed::NativeCheckedHashMap);
            }
            if self.contains(RuntimeNeed::NativeDecimalSymbols)
                || self.contains(RuntimeNeed::NativeCheckedHashMap)
                || self.contains(RuntimeNeed::NativeCheckedTreeMap)
                || self.contains(RuntimeNeed::NativeCheckedReferenceSort)
                || self.contains(RuntimeNeed::NativeCheckedComparable)
                || self.contains(RuntimeNeed::NativeMethodReflection)
                || self.contains(RuntimeNeed::NativeCloseable)
                || self.contains(RuntimeNeed::NativeIteratorObject)
                || self.contains(RuntimeNeed::NativeListView)
                || self.contains(RuntimeNeed::NativeCollectionView)
            {
                self.0.insert(RuntimeNeed::ErasedObjectCore);
            }
            if self.contains(RuntimeNeed::NativeProperties) {
                // Fixed Properties entries retain canonical Object operations.
                // Text/iterator assembly uses the separate producer recipes;
                // this token does not force unrelated native text facades.
                self.0.insert(RuntimeNeed::ErasedObjectCore);
            }
            if self.contains(RuntimeNeed::ErasedSequenceFactories) {
                self.0.insert(RuntimeNeed::ErasedObjectCore);
                self.0.insert(RuntimeNeed::NativeTextFacades);
            }
            // Native operation views contain their original Object projection
            // and checked recovery adapters. This is a recipe dependency, not
            // a second source/admission query.
            if self.contains(RuntimeNeed::NativeTextFacades) {
                self.0.insert(RuntimeNeed::ErasedObjectCore);
                self.0.insert(RuntimeNeed::ErasedSequenceFactories);
            }
            if before == self.0.len() { return self; }
        }
    }
    pub(crate) fn extend(&mut self, other: &Self) {
        if let Some(frame) = &other.1 {
            if let Some(previous) = &self.1 { assert_eq!(previous, frame, "cross-frame runtime requirement"); }
            else { self.1 = Some(frame.clone()); }
        }
        self.0.extend(other.0.iter().copied());
    }
    pub(crate) fn of_expr(expr: &RustExpr) -> Self {
        let mut collector = Collector::new(None); collector.expression(expr);
        collector.needs.1 = collector.observed_frame;
        collector.needs
    }
    pub(crate) fn preserve(self, expr: RustExpr) -> RustExpr {
        if self.is_empty() { expr } else { RustExpr::WithRuntime { expr: Box::new(expr), needs: self } }
    }
}

#[derive(Debug, Clone)]
struct FrameIdentity(Arc<()>);
impl PartialEq for FrameIdentity {
    fn eq(&self, other: &Self) -> bool { Arc::ptr_eq(&self.0, &other.0) }
}
impl Eq for FrameIdentity {}

/// A fragment retains the requirements of exactly the expressions rendered
/// into it. Text rewrites cannot discard this metadata. No mutable demand sink
/// exists: dropping an alternative drops its fragment and all its requirements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RenderedFragment {
    text: String,
    needs: RuntimeNeeds,
    frame: Option<FrameIdentity>,
}
impl RenderedFragment {
    pub(crate) fn text(&self) -> &str { &self.text }
    pub(crate) fn static_text(text: impl Into<String>) -> Self {
        Self { text: text.into(), needs: RuntimeNeeds::default(), frame: None }
    }
    pub(crate) fn requiring(mut self, need: RuntimeNeed) -> Self {
        self.needs.extend(&RuntimeNeeds::one(need));
        self
    }
    pub(crate) fn map_text(mut self, f: impl FnOnce(String) -> String) -> Self {
        self.text = f(self.text); self
    }
    pub(crate) fn combine(text: impl Into<String>, parts: &[&Self]) -> Self {
        let mut result = Self::static_text(text);
        for part in parts {
            if let Some(frame) = &part.frame {
                if let Some(previous) = &result.frame { assert_eq!(previous, frame, "cross-frame runtime fragment"); }
                else { result.frame = Some(frame.clone()); }
            }
            result.needs.extend(&part.needs);
        }
        result
    }
    pub(crate) fn into_expr(mut self) -> RustExpr {
        if let Some(frame) = self.frame { self.needs.1 = Some(frame); }
        self.needs.preserve(RustExpr::Raw(self.text))
    }
    pub(crate) fn into_item(self) -> RustItem { RustItem::RuntimeRaw(self) }
}

#[derive(Debug)]
pub(crate) struct RuntimeSupportFrame { identity: FrameIdentity }
impl RuntimeSupportFrame {
    pub(crate) fn new() -> Self { Self { identity: FrameIdentity(Arc::new(())) } }
    fn bind(&self, mut fragment: RenderedFragment) -> RenderedFragment {
        if let Some(frame) = &fragment.frame { assert_eq!(frame, &self.identity, "cross-frame runtime fragment"); }
        fragment.frame = Some(self.identity.clone()); fragment
    }
    pub(crate) fn render_expr(&self, expr: &RustExpr) -> RenderedFragment {
        let mut collector = Collector::new(Some(&self.identity));
        collector.expression(expr);
        self.bind(RenderedFragment { text: crate::emit::emit_expr(expr), needs: collector.needs, frame: None })
    }
    pub(crate) fn render_statements(&self, statements: &[crate::rust_ir::RustStmt], indent: usize) -> RenderedFragment {
        use crate::rust_ir::visit_mut::VisitMut;
        let mut collector = Collector::new(Some(&self.identity));
        for statement in statements { collector.visit_stmt(&mut statement.clone()); }
        self.bind(RenderedFragment { text: crate::emit::emit_statements(statements, indent), needs: collector.needs, frame: None })
    }
    pub(crate) fn render_file(&self, file: &RustFile) -> RenderedFragment {
        self.bind(RenderedFragment { text: crate::emit::emit_file(file), needs: self.collect(file), frame: None })
    }
    /// Support is finalized before the legacy emitted-namespace validators.
    /// Their input stays the ordinary IR, byte-for-byte identical on emission.
    pub(crate) fn erase_metadata(&self, file: &mut RustFile) {
        self.collect(file); // Reject a foreign fragment before losing its frame.
        struct Erase;
        impl crate::rust_ir::visit_mut::VisitMut for Erase {
            fn visit_expr(&mut self, expr: &mut RustExpr) {
                while let RustExpr::WithRuntime { expr: inner, .. } = expr {
                    *expr = *inner.clone();
                }
                crate::rust_ir::visit_mut::walk_expr(self, expr);
            }
        }
        use crate::rust_ir::visit_mut::VisitMut;
        file.items.retain(|item| !matches!(item, RustItem::RuntimeRaw(fragment) if fragment.text.is_empty()));
        for item in &mut file.items {
            if let RustItem::RuntimeRaw(fragment) = item { *item = RustItem::Raw(fragment.text.clone()); }
            match item {
                RustItem::Function(function) => for stmt in &mut function.body { Erase.visit_stmt(stmt); },
                RustItem::Impl(implementation) => {
                    for constant in &mut implementation.associated_consts { Erase.visit_expr(&mut constant.value); }
                    for function in &mut implementation.functions { for stmt in &mut function.body { Erase.visit_stmt(stmt); } }
                }
                _ => {}
            }
        }
    }
    pub(crate) fn collect(&self, file: &RustFile) -> RuntimeNeeds {
        let mut collector = Collector::new(Some(&self.identity));
        for item in &file.items { collector.item(item); }
        collector.needs
    }
}

struct Collector<'a> { frame: Option<&'a FrameIdentity>, observed_frame: Option<FrameIdentity>, needs: RuntimeNeeds }
impl<'a> Collector<'a> {
    fn new(frame: Option<&'a FrameIdentity>) -> Self { Self { frame, observed_frame: None, needs: RuntimeNeeds::default() } }
    fn fragment(&mut self, fragment: &RenderedFragment) {
        if let (Some(want), Some(actual)) = (self.frame, fragment.frame.as_ref()) {
            assert_eq!(want, actual, "cross-frame runtime fragment");
        }
        if let Some(actual) = fragment.frame.as_ref() {
            if let Some(previous) = self.observed_frame.as_ref() { assert_eq!(previous, actual, "cross-frame runtime fragment"); }
            else { self.observed_frame = Some(actual.clone()); }
        }
        self.needs.extend(&fragment.needs);
    }
    fn expression(&mut self, expression: &RustExpr) {
        use crate::rust_ir::visit_mut::VisitMut;
        self.visit_expr(&mut expression.clone());
    }
    fn statement(&mut self, statement: &RustStmt) {
        use crate::rust_ir::visit_mut::VisitMut;
        self.visit_stmt(&mut statement.clone());
    }
    fn item(&mut self, item: &RustItem) {
        match item {
            RustItem::RuntimeRaw(fragment) => self.fragment(fragment),
            RustItem::Function(function) => for stmt in &function.body { self.statement(stmt); },
            RustItem::Impl(implementation) => {
                for constant in &implementation.associated_consts { self.expression(&constant.value); }
                for function in &implementation.functions { for stmt in &function.body { self.statement(stmt); } }
            }
            RustItem::Struct(_) | RustItem::Comment(_) | RustItem::Raw(_) => {}
        }
    }
}
impl crate::rust_ir::visit_mut::VisitMut for Collector<'_> {
    fn visit_expr(&mut self, expr: &mut RustExpr) {
        match expr {
            RustExpr::WithRuntime { needs, .. } => {
                if let (Some(want), Some(actual)) = (self.frame, needs.1.as_ref()) { assert_eq!(want, actual, "cross-frame runtime requirement"); }
                if let Some(actual) = &needs.1 {
                    if let Some(previous) = &self.observed_frame { assert_eq!(previous, actual, "cross-frame runtime requirement"); }
                    else { self.observed_frame = Some(actual.clone()); }
                }
                self.needs.extend(needs);
            },
            _ => {}
        }
        crate::rust_ir::visit_mut::walk_expr(self, expr);
    }
}

/// Pure context-free conversion combinators may render an expression before a
/// lowering frame commits it. Such a fragment owns its complete typed input;
/// it has no frame/source authority and is bound when the enclosing output is
/// committed. Already-bound fragments retain and validate their identity.
pub(crate) fn render_conversion_expr(expr: &RustExpr) -> RenderedFragment {
    let mut collector = Collector::new(None);
    collector.expression(expr);
    RenderedFragment { text: crate::emit::emit_expr(expr), needs: collector.needs, frame: collector.observed_frame }
}

#[cfg(test)]
mod fragment_contracts {
    use super::*;
    fn required() -> RustExpr {
        RustExpr::WithRuntime { expr: Box::new(RustExpr::path(["selected_factory"])),
            needs: RuntimeNeeds::one(RuntimeNeed::ErasedSequenceFactories) }
    }
    #[test]
    fn committed_fragments_keep_typed_needs_without_text_or_speculation_inference() {
        let frame = RuntimeSupportFrame::new();
        let discarded = frame.render_expr(&required());
        assert!(discarded.needs.contains(RuntimeNeed::ErasedSequenceFactories));
        drop(discarded);
        assert!(frame.collect(&RustFile::default()).is_empty());
        let plain = frame.render_expr(&RustExpr::Raw("selected_factory()".into()));
        assert!(plain.needs.is_empty(), "helper-like text has no typed demand");
        let fragment = frame.render_expr(&required()).map_text(|code| format!("Some({code})"));
        let combined = RenderedFragment::combine(format!("{};", fragment.text()), &[&fragment]);
        let file = RustFile { items: vec![combined.into_item()] };
        assert!(frame.collect(&file).contains(RuntimeNeed::ErasedSequenceFactories));
        let builder = FragmentBuilder::new(Some(&frame));
        let discarded: Option<String> = builder.transaction(|branch| {
            let _ = branch.render_expr(&required());
            None
        });
        assert!(discarded.is_none());
        let no_code = builder.transaction_value(|branch| {
            let _ = branch.render_expr(&required());
            crate::representation_lowering::RepresentationTypeEmission::LowerAsConcreteStruct
        });
        assert!(matches!(no_code, crate::representation_lowering::RepresentationTypeEmission::LowerAsConcreteStruct));
        assert!(RuntimeNeeds::of_expr(&builder.finish(RustExpr::Raw("plain()".into()))).is_empty());
        let statements = [crate::rust_ir::RustStmt::Expr(required())];
        let direct = frame.render_statements(&statements, 2);
        assert_eq!(direct.text(), crate::emit::emit_statements(&statements, 2));
        assert!(direct.needs.contains(RuntimeNeed::ErasedSequenceFactories));
        let builder = FragmentBuilder::new(Some(&frame));
        let rendered = builder.render_statements(&statements, 2);
        assert!(RuntimeNeeds::of_expr(&builder.finish(RustExpr::Raw(rendered))).contains(RuntimeNeed::ErasedSequenceFactories));
        let builder = FragmentBuilder::new(Some(&frame));
        let committed = builder.transaction(|branch| Some(branch.render_expr(&required()))).unwrap();
        assert!(RuntimeNeeds::of_expr(&builder.finish(RustExpr::Raw(committed))).contains(RuntimeNeed::ErasedSequenceFactories));
    }
    #[test]
    fn framed_fragments_reject_foreign_file_and_pure_conversion_keeps_binding() {
        let frame = RuntimeSupportFrame::new();
        let other = RuntimeSupportFrame::new();
        let bound = frame.render_expr(&required()).into_expr();
        let converted = render_conversion_expr(&bound).map_text(|code| format!("({code}).clone()"));
        assert!(frame.render_expr(&converted.clone().into_expr()).needs.contains(RuntimeNeed::ErasedSequenceFactories));
        assert!(std::panic::catch_unwind(|| other.render_expr(&converted.into_expr())).is_err());
        fn raw(text: &str) -> RustFile { RustFile { items: vec![RustItem::Raw(text.into())] } }
        for imported in ["use std::cmp::Ordering;", "use std::cmp::{Ordering};", "use std::cmp::Ordering as Ordering;", "use std::cmp::Ordering as r#Ordering;"] {
            assert!(namespace_conflicts(&raw(imported), &raw("struct Ordering;")).contains(&"type:Ordering".into()));
        }
        assert!(namespace_conflicts(&raw("struct Wrapper(u8);"), &raw("fn Wrapper() {} ")).contains(&"value:Wrapper".into()));
        assert!(namespace_conflicts(&raw("use std::cmp::Ordering as RustOrdering;"), &raw("struct Ordering;")).is_empty());
        for imported in ["use std::cmp::self;", "use std::cmp::{self};"] {
            assert!(namespace_conflicts(&raw(imported), &raw("struct cmp;")).contains(&"type:cmp".into()));
        }
    }
}

/// Local IR-to-text transaction. It is never installed in LowerCtx or shared
/// with planning. A failed renderer's fork is dropped without publication.
pub(crate) struct FragmentBuilder<'a> {
    frame: Option<&'a RuntimeSupportFrame>,
    needs: std::cell::RefCell<RuntimeNeeds>,
}
impl<'a> FragmentBuilder<'a> {
    pub(crate) fn new(frame: Option<&'a RuntimeSupportFrame>) -> Self { Self { frame, needs: std::cell::RefCell::new(RuntimeNeeds::default()) } }
    pub(crate) fn render_expr(&self, expr: &RustExpr) -> String {
        let fragment = match self.frame {
            Some(frame) => frame.render_expr(expr),
            None => render_conversion_expr(expr),
        };
        let mut needs = fragment.needs;
        if let Some(frame) = fragment.frame { needs.1 = Some(frame); }
        self.needs.borrow_mut().extend(&needs);
        fragment.text
    }
    pub(crate) fn render_statements(&self, statements: &[crate::rust_ir::RustStmt], indent: usize) -> String {
        use crate::rust_ir::visit_mut::VisitMut;
        let fragment = match self.frame {
            Some(frame) => frame.render_statements(statements, indent),
            None => {
                let mut collector = Collector::new(None);
                for statement in statements { collector.visit_stmt(&mut statement.clone()); }
                RenderedFragment { text: crate::emit::emit_statements(statements, indent), needs: collector.needs, frame: collector.observed_frame }
            }
        };
        let mut needs = fragment.needs;
        if let Some(frame) = fragment.frame { needs.1 = Some(frame); }
        self.needs.borrow_mut().extend(&needs);
        fragment.text
    }
    pub(crate) fn render_file(&self, file: &RustFile) -> String {
        let fragment = match self.frame {
            Some(frame) => frame.render_file(file),
            None => {
                let mut collector = Collector::new(None);
                for item in &file.items { collector.item(item); }
                RenderedFragment { text: crate::emit::emit_file(file), needs: collector.needs, frame: collector.observed_frame }
            }
        };
        let mut needs = fragment.needs;
        if let Some(frame) = fragment.frame { needs.1 = Some(frame); }
        self.needs.borrow_mut().extend(&needs);
        fragment.text
    }
    pub(crate) fn transaction<T>(&self, render: impl FnOnce(&Self) -> Option<T>) -> Option<T> {
        let tentative = Self::new(self.frame);
        let result = render(&tentative)?;
        self.needs.borrow_mut().extend(&tentative.needs.into_inner());
        Some(result)
    }
    pub(crate) fn transaction_value<T: CompleteRenderValue>(&self, render: impl FnOnce(&Self) -> T) -> T {
        let tentative = Self::new(self.frame);
        let result = render(&tentative);
        if result.has_code() { self.needs.borrow_mut().extend(&tentative.needs.into_inner()); }
        result
    }
    pub(crate) fn finish<T: RuntimeCommit>(self, value: T) -> T { value.with_runtime(self.needs.into_inner()) }
    pub(crate) fn finish_into_file(self, file: &mut RustFile) {
        let needs = self.needs.into_inner();
        if !needs.is_empty() {
            let fragment = RenderedFragment { text: String::new(), frame: needs.1.clone(), needs };
            file.items.push(RustItem::RuntimeRaw(fragment));
        }
    }
}

pub(crate) trait RuntimeCommit: Sized { fn with_runtime(self, needs: RuntimeNeeds) -> Self; }
impl RuntimeCommit for RustExpr { fn with_runtime(self, needs: RuntimeNeeds) -> Self { needs.preserve(self) } }
impl RuntimeCommit for (RustExpr, crate::slot_shape::RustSlotShape) {
    fn with_runtime(self, needs: RuntimeNeeds) -> Self { (needs.preserve(self.0), self.1) }
}
impl RuntimeCommit for Vec<RustItem> {
    fn with_runtime(mut self, needs: RuntimeNeeds) -> Self {
        if !needs.is_empty() { self.push(RustItem::RuntimeRaw(RenderedFragment { text: String::new(), frame: needs.1.clone(), needs })); }
        self
    }
}
impl<T: RuntimeCommit> RuntimeCommit for Option<T> {
    fn with_runtime(self, needs: RuntimeNeeds) -> Self { self.map(|value| value.with_runtime(needs)) }
}

/// Validate actual root declarations of the selected support prefix. This
/// parser is used only for namespace ownership, never to discover demands.
/// Associated methods/block-local declarations do not own the root namespace.
pub(crate) fn namespace_conflicts(runtime: &RustFile, source: &RustFile) -> Vec<String> {
    #[derive(Default)]
    struct Names { types: BTreeSet<String>, values: BTreeSet<String>, unresolved_glob: bool }
    fn use_binding(names: &mut Names, node: tree_sitter::Node<'_>, text: &str, prefix: Option<&str>) {
        fn leaf<'a>(node: tree_sitter::Node<'_>, text: &'a str) -> Option<&'a str> {
            let name = node.child_by_field_name("name").and_then(|name| text.get(name.byte_range()));
            if name == Some("self") {
                return node.child_by_field_name("path").and_then(|path| leaf(path, text));
            }
            name.or_else(|| text.get(node.byte_range()))
        }
        let binding = match node.kind() {
            "use_list" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) { use_binding(names, child, text, prefix); }
                return;
            }
            "scoped_use_list" => {
                let prefix = node.child_by_field_name("path").and_then(|path| leaf(path, text));
                if let Some(list) = node.child_by_field_name("list") { use_binding(names, list, text, prefix); }
                return;
            }
            "use_as_clause" => node.child_by_field_name("alias").and_then(|alias| text.get(alias.byte_range())),
            "use_wildcard" => { names.unresolved_glob = true; return; }
            "self" => prefix,
            _ => leaf(node, text),
        };
        if let Some(binding) = binding.filter(|name| *name != "_") {
            // A use can bind either namespace; without a Rust resolver the
            // honest bounded rule is to reject a collision in either one.
            let binding = binding.strip_prefix("r#").unwrap_or(binding).to_string();
            names.types.insert(binding.clone()); names.values.insert(binding);
        }
    }
    fn raw(names: &mut Names, text: &str) {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into()).expect("Rust namespace grammar");
        let tree = parser.parse(text, None).expect("selected runtime/source namespace");
        let root = tree.root_node(); let mut cursor = root.walk();
        for node in root.named_children(&mut cursor) {
            if node.kind() == "use_declaration" {
                if let Some(argument) = node.child_by_field_name("argument") { use_binding(names, argument, text, None); }
                continue;
            }
            let Some(name) = node.child_by_field_name("name").and_then(|node| text.get(node.byte_range())) else { continue; };
            match node.kind() {
                "struct_item" => {
                    names.types.insert(name.into());
                    if node.child_by_field_name("body").is_none_or(|body| body.kind() == "ordered_field_declaration_list") { names.values.insert(name.into()); }
                }
                "enum_item" | "union_item" | "trait_item" | "type_item" | "mod_item" => { names.types.insert(name.into()); }
                "function_item" | "const_item" | "static_item" => { names.values.insert(name.into()); }
                _ => {}
            }
        }
    }
    fn collect(file: &RustFile) -> Names {
        let mut names = Names::default();
        for item in &file.items {
            match item {
                RustItem::Struct(value) => {
                    names.types.insert(value.name.clone());
                    if value.is_unit { names.values.insert(value.name.clone()); }
                }
                RustItem::Function(value) => { names.values.insert(value.name.clone()); }
                RustItem::Raw(text) => raw(&mut names, text),
                RustItem::RuntimeRaw(fragment) => raw(&mut names, fragment.text()),
                RustItem::Impl(_) | RustItem::Comment(_) => {}
            }
        }
        names
    }
    let runtime = collect(runtime); let source = collect(source);
    let mut conflicts = runtime.types.intersection(&source.types).map(|name| format!("type:{name}"))
        .chain(runtime.values.intersection(&source.values).map(|name| format!("value:{name}"))).collect::<Vec<_>>();
    if (runtime.unresolved_glob && (!source.types.is_empty() || !source.values.is_empty()))
        || (source.unresolved_glob && (!runtime.types.is_empty() || !runtime.values.is_empty())) {
        conflicts.push("unresolved-root-use-glob".into());
    }
    conflicts
}

// This sealed set deliberately excludes Option: an optional renderer must use
// transaction(), whose None path cannot commit its tentative requirements.
mod complete_render_value {
    pub trait Sealed {}
    impl Sealed for String {}
    impl<T: super::CompleteRenderValue> Sealed for Vec<T> {}
    impl Sealed for crate::representation_lowering::RepresentationTypeEmission {}
}
pub(crate) trait CompleteRenderValue: complete_render_value::Sealed { fn has_code(&self) -> bool; }
impl CompleteRenderValue for String { fn has_code(&self) -> bool { !self.is_empty() } }
impl<T: CompleteRenderValue> CompleteRenderValue for Vec<T> { fn has_code(&self) -> bool { self.iter().any(CompleteRenderValue::has_code) } }
impl CompleteRenderValue for crate::representation_lowering::RepresentationTypeEmission {
    fn has_code(&self) -> bool {
        match self {
            Self::RawRustItem(text) => !text.is_empty(),
            Self::LowerAsConcreteStruct => false,
        }
    }
}

#[cfg(test)]
mod properties_support_contracts {
    use super::*;
    #[test]
    fn committed_properties_demand_keeps_only_its_required_erased_core_dependency() {
        let needs=RuntimeNeeds::one(RuntimeNeed::NativeProperties).dependency_closure();
        assert!(needs.contains(RuntimeNeed::NativeProperties));
        assert!(needs.contains(RuntimeNeed::ErasedObjectCore));
        assert!(!needs.contains(RuntimeNeed::NativeTextFacades));
        assert!(!needs.contains(RuntimeNeed::NativeStreams));
        let value=needs.preserve(RustExpr::Literal("0".into()));
        assert!(RuntimeNeeds::of_expr(&value).contains(RuntimeNeed::NativeProperties));
        assert!(RuntimeNeeds::of_expr(&RustExpr::Literal("0".into())).is_empty());
    }
}
