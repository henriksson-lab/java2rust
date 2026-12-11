//! How values of a source type are held for
//! [0002b](../claude_audits/0002b-shared-representation-design.md).
//!
//! Java is a reference-semantics language for every non-primitive type, and
//! `ObjectRepresentation` has no shared case, so lowering answers "I need a
//! second handle to this object" with `clone()`. Where that copy is observable
//! the output compiles and computes a different answer
//! ([0002](../claude_audits/0002-object-aliasing-has-no-representation.md)).
//!
//! This module started as the measurement layer: compute the decision and report
//! where lowering disagrees with it, turning "we do not know how big 0002b is"
//! into a number. It now also supplies the storage placement consumed by slot
//! rendering and handle wrapping for the implemented `SharedImmutable` and
//! single-threaded `SharedLocal` and thread-reachable `SharedSync` tiers.
//!
//! ## Per type, not per allocation site
//!
//! A translator emits one struct definition and one set of method signatures per
//! Java type. If two allocation sites of `Node` had different Rust types then
//! `Node b = a;` between them would not typecheck, so precision per site cannot
//! be spent. The decision is one per source type, taken as the join over every
//! use — the same way `HierarchyStrategy` is already decided.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::DiagnosticBag;
use crate::facts::FactSet;
use crate::java_ir::{
    Block, CallKind, ConstructorDecl, Expr, JavaType, LambdaBody, Member, MethodDecl, Modifier,
    Program, Stmt, SwitchLabel, TypeDecl, TypeKind, WildcardBound,
};
use crate::usage::{BindingUse, CallArgumentBoundary, MethodUsageFacts, UsageFacts};

/// Allowed source declarations plus their original Java owner identities.
/// Keep aliases attached when a subset is cloned/extended: a qualified native
/// descriptor must never be admitted by a leaf-name match, while a qualified
/// source declaration can still use its canonical or binary spelling.
#[derive(Clone)]
struct SourceStorageNames {
    names: std::sync::Arc<BTreeSet<String>>,
    aliases: std::sync::Arc<BTreeMap<String, Option<String>>>,
    all_names: std::sync::Arc<BTreeSet<String>>,
}

impl SourceStorageNames {
    fn new(program: &Program) -> Self {
        let mut all_names = BTreeSet::new();
        for ty in &program.types { collect_all_source_type_names(ty, &mut all_names); }
        Self { names: std::sync::Arc::new(BTreeSet::new()), aliases: std::sync::Arc::new(crate::resolve::source_type_identity_aliases(program).aliases), all_names: std::sync::Arc::new(all_names) }
    }

    fn with_names(&self, names: BTreeSet<String>) -> Self {
        let mut result = self.clone(); result.names = std::sync::Arc::new(names); result
    }

    fn full_inventory(&self) -> Self {
        Self { names: self.all_names.clone(), aliases: self.aliases.clone(), all_names: self.all_names.clone() }
    }

    fn qualified_source(&self, name: &str) -> Option<String> {
        crate::resolve::resolve_qualified_source_alias(name, &|key| self.aliases.get(key).and_then(Option::as_deref))
            .filter(|target| self.names.contains(*target)).map(str::to_owned)
    }
}

impl std::ops::Deref for SourceStorageNames {
    type Target = BTreeSet<String>;
    fn deref(&self) -> &Self::Target { &self.names }
}
impl std::ops::DerefMut for SourceStorageNames {
    fn deref_mut(&mut self) -> &mut Self::Target { std::sync::Arc::make_mut(&mut self.names) }
}
impl<'a> IntoIterator for &'a SourceStorageNames {
    type Item = &'a String;
    type IntoIter = std::collections::btree_set::Iter<'a, String>;
    fn into_iter(self) -> Self::IntoIter { self.names.iter() }
}

/// How values of a source type are held.
///
/// Ordered by how much sharing must be supported. The plan takes the join over
/// all uses, so the order must be monotone: adding a use can only move a type
/// up, which is what makes the fixpoint terminate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageStrategy {
    /// No observable aliasing anywhere. Today's behaviour — and, once this is
    /// consulted, a justified choice rather than an assumed one.
    Value,
    /// Aliased, never mutated after sharing. `Rc<T>`: no borrow flag, no panic
    /// risk.
    SharedImmutable,
    /// Aliased and mutated, single-threaded. `Rc<RefCell<T>>`.
    SharedLocal,
    /// Aliased and mutated, reachable across a thread boundary.
    /// `Arc<Mutex<T>>`.
    SharedSync,
}

#[cfg(test)]
mod interface_identity_storage_tests {
    use super::*;
    use crate::parser::parse_java_source;

    fn strategy_of(source: &str, type_name: &str) -> StorageStrategy {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        plan_storage_strategies(&resolved.program, &usage).strategy(type_name)
    }

    #[test]
    fn base_field_alias_write_requires_mutable_subclass_payloads() {
        let source = "class Base { int value; } class Left extends Base {} class Right extends Base {} class Use { static int run(Left first, Right second) { Base a = first; Base b = second; a.value = 7; b.value = 9; return first.value + second.value; } }";
        for name in ["Base", "Left", "Right"] {
            assert_eq!(
                strategy_of(source, name),
                StorageStrategy::SharedLocal,
                "{name}"
            );
        }
    }

    #[test]
    fn superclass_construction_alone_keeps_shared_subclass_immutable() {
        let source = "class Base { int value; Base() { this.value = 7; } } class Child extends Base {} class Use { static boolean same(Child first, Child second) { return first == second; } }";
        assert_eq!(
            strategy_of(source, "Child"),
            StorageStrategy::SharedImmutable
        );
    }

    #[test]
    fn aliased_base_storage_preserves_unaliased_subclass_allocations() {
        let source = include_str!("../tests/fixtures/source_carrier_map_values.java");
        for name in ["StoredNode", "StoredLeaf"] {
            assert_eq!(
                strategy_of(source, name),
                StorageStrategy::SharedLocal,
                "{name}"
            );
        }
    }

    #[test]
    fn source_interface_implementor_gets_identity_preserving_handle() {
        assert_eq!(
            strategy_of(
                r#"
interface Item { int value(); }
class Concrete implements Item {
    public int value() { return 1; }
}
class Factory { static Item make() { return new Concrete(); } }
"#,
                "Concrete",
            ),
            StorageStrategy::SharedImmutable,
        );
    }

    #[test]
    fn unused_interface_declaration_does_not_force_shared_storage() {
        assert_eq!(
            strategy_of(
                r#"
interface Item { int value(); }
class Concrete implements Item {
    public int value() { return 1; }
}
"#,
                "Concrete",
            ),
            StorageStrategy::Value,
        );
    }

    #[test]
    fn local_native_sam_conversions_require_shared_mutable_source_storage() {
        assert_eq!(
            strategy_of(
                include_str!("../tests/fixtures/native_functional_alias.java"),
                "LocalCounter",
            ),
            StorageStrategy::SharedLocal
        );
        assert_eq!(
            strategy_of(
                include_str!("../tests/fixtures/checked_iterable.java"),
                "MutableIterable"
            ),
            StorageStrategy::SharedLocal,
        );
    }

    #[test]
    fn inherited_platform_sam_value_contract_preserves_source_identity() {
        assert_eq!(
            strategy_of(
                include_str!("../tests/fixtures/source_list_projection.java"),
                "ProjectedSourceList"
            ),
            StorageStrategy::SharedLocal,
        );
        assert_eq!(
            strategy_of(
                "import java.util.*; class UnusedList extends AbstractList<Integer> { public int size() { return 1; } public Integer get(int index) { return 3; } }",
                "UnusedList"
            ),
            StorageStrategy::Value,
        );
        assert_eq!(
            strategy_of(
                "class AbstractList {} class OtherList extends AbstractList { int n; void set() { n++; } } class Use { Iterable<Integer> values; }",
                "OtherList"
            ),
            StorageStrategy::Value,
        );
    }

    #[test]
    fn inherited_interface_implementor_gets_mutable_shared_handle() {
        assert_eq!(
            strategy_of(
                r#"
interface Counter { int get(); void set(int value); }
abstract class Base implements Counter {}
class Concrete extends Base {
    int value;
    public int get() { return value; }
    public void set(int value) { this.value = value; }
}
class Factory { static Counter make() { return new Concrete(); } }
"#,
                "Concrete",
            ),
            StorageStrategy::SharedLocal,
        );
    }

    #[test]
    fn thread_reachable_interface_implementor_gets_sync_shared_handle() {
        assert_eq!(
            strategy_of(
                r#"
interface Item { int value(); }
class Worker implements Item, Runnable {
    int value;
    public int value() { return value; }
    public void run() { value++; }
}
class Factory { static Item make() { return new Worker(); } }
"#,
                "Worker",
            ),
            StorageStrategy::SharedSync,
        );
    }
    #[test]
    fn static_interface_storage_reaches_inherited_implementors_and_payloads() {
        let source = r#"
interface Parent { int get(); }
interface Child extends Parent {}
class Payload { int value; }
class Concrete implements Child {
    final Payload payload = new Payload();
    public int get() { return payload.value; }
}
class Other implements Parent { public int get() { return 7; } }
class Holder {
    static final Holder DEFAULT = new Holder();
    final Parent value = make();
    static Parent make() { return new Concrete(); }
}
"#;
        for (source, expected) in [
            (source.to_string(), true),
            (
                source.replace("static final Holder DEFAULT = new Holder();", ""),
                false,
            ),
        ] {
            let parsed = parse_java_source(&source);
            let reachable = statically_reachable_source_type_names(&parsed.program);
            for name in ["Concrete", "Other", "Payload"] {
                assert_eq!(reachable.contains(name), expected, "{name}: {reachable:?}");
            }
        }
    }
}

impl StorageStrategy {
    /// Join is max, because the order is "how much sharing must be supported".
    pub fn join(self, other: Self) -> Self {
        self.max(other)
    }

    pub fn is_shared(self) -> bool {
        self != StorageStrategy::Value
    }

    pub fn name(self) -> &'static str {
        match self {
            StorageStrategy::Value => "Value",
            StorageStrategy::SharedImmutable => "SharedImmutable",
            StorageStrategy::SharedLocal => "SharedLocal",
            StorageStrategy::SharedSync => "SharedSync",
        }
    }
}

/// How a value of a type can become reachable from somewhere else.
///
/// Ordered: a later variant subsumes an earlier one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Escape {
    #[default]
    LocalOnly,
    Returned,
    Stored,
    UnknownBoundary,
}

/// The evidence behind one type's decision, kept so the report can say *why*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeStorageFacts {
    escape: Escape,
    /// `T b = a;` with `a` a bare handle — the shape that makes lowering clone.
    locally_aliased: bool,
    /// A Java object protocol is invoked through a shared reference (`&dyn Any`).
    /// Its canonical carrier must retain identity and provide interior access
    /// when an override mutates the receiver, even
    /// when the program has not introduced a second local alias yet.
    borrowed_object_dispatch: bool,
    /// Any field write through a value of the type, or a method that writes
    /// through its receiver.
    mutated: bool,
    /// Reachable from a thread entry point.
    threaded: bool,
    /// Whether every trait this type is reached through can forward a handle.
    ///
    /// A generated trait with a `&mut self` method has no
    /// `impl<..> Trait for Rc<..>`, so a wrapped value cannot satisfy a Java
    /// bound like `Standards<T extends HeaderLine>`. That makes forwardability a
    /// **precondition of the tier**, not a consequence: without it the wrap
    /// produces `doesn't satisfy Rc<FormatLine>: HeaderLineBound`.
    /// See [0002b](../claude_audits/0002b-shared-representation-design.md).
    surface_forwardable: bool,
    /// Whether the absence of mutation could be *proved*.
    ///
    /// `mutated` says a mutation was seen; this says the walk was able to see
    /// them all. A field write through a receiver it cannot type clears this,
    /// and without it a type cannot be `SharedImmutable` however clean it looks.
    mutation_provably_absent: bool,
    /// Reachable from a Java `static` field.
    ///
    /// Independent of `threaded`, and it forces the same answer for a different
    /// reason. [0030](../claude_audits/done/0030-java-statics-are-thread-local.md)
    /// made every Java `static` a process-wide `std::sync::Mutex`, and a
    /// `static` in Rust must be `Sync` — so a type a Java `static` can reach
    /// must be `Send + Sync` **in a single-threaded program with no `Thread`
    /// anywhere**. `Rc` is neither; `Arc` is both.
    static_reachable: bool,
    /// Construction requires the stable identity of `this`, including a
    /// self-retaining field or a callee/callback which may observe it.
    /// Wrapping the completed value at its caller is too late for this case.
    constructor_self_escapes: bool,
    /// Construction writes through an already allocated canonical header.
    /// This is independent of mutation by methods after successful construction.
    constructor_mutates_canonical_self: bool,
}

impl Default for TypeStorageFacts {
    fn default() -> Self {
        Self {
            escape: Escape::default(),
            locally_aliased: false,
            borrowed_object_dispatch: false,
            mutated: false,
            threaded: false,
            // Absence of mutation is assumed provable until the walk meets a
            // field write it cannot attribute to a type.
            mutation_provably_absent: true,
            static_reachable: false,
            constructor_self_escapes: false,
            constructor_mutates_canonical_self: false,
            // Assumed forwardable until the surface is examined; the plan sets
            // this for every declared type before any placement is read.
            surface_forwardable: true,
        }
    }
}

impl TypeStorageFacts {
    pub fn escape(&self) -> Escape {
        self.escape
    }

    pub fn locally_aliased(&self) -> bool {
        self.locally_aliased
    }

    pub fn mutated(&self) -> bool {
        self.mutated
    }

    pub fn threaded(&self) -> bool {
        self.threaded
    }

    pub fn surface_forwardable(&self) -> bool {
        self.surface_forwardable
    }

    pub fn mutation_provably_absent(&self) -> bool {
        self.mutation_provably_absent
    }

    pub fn static_reachable(&self) -> bool {
        self.static_reachable
    }

    pub fn constructor_self_escapes(&self) -> bool {
        self.constructor_self_escapes
    }

    pub fn constructor_mutates_canonical_self(&self) -> bool {
        self.constructor_mutates_canonical_self
    }

    pub fn with_escape(mut self, escape: Escape) -> Self {
        self.escape = escape;
        self
    }

    pub fn with_locally_aliased(mut self, locally_aliased: bool) -> Self {
        self.locally_aliased = locally_aliased;
        self
    }

    pub fn with_mutated(mut self, mutated: bool) -> Self {
        self.mutated = mutated;
        self
    }

    pub fn with_threaded(mut self, threaded: bool) -> Self {
        self.threaded = threaded;
        self
    }

    pub fn with_surface_forwardable(mut self, surface_forwardable: bool) -> Self {
        self.surface_forwardable = surface_forwardable;
        self
    }

    pub fn with_mutation_provably_absent(mut self, mutation_provably_absent: bool) -> Self {
        self.mutation_provably_absent = mutation_provably_absent;
        self
    }

    pub fn with_static_reachable(mut self, static_reachable: bool) -> Self {
        self.static_reachable = static_reachable;
        self
    }

    /// Conservative merge of two observations for the same source type.
    pub fn join(&mut self, other: TypeStorageFacts) {
        self.escape = self.escape.max(other.escape);
        self.locally_aliased |= other.locally_aliased;
        self.borrowed_object_dispatch |= other.borrowed_object_dispatch;
        self.mutated |= other.mutated;
        self.threaded |= other.threaded;
        self.mutation_provably_absent &= other.mutation_provably_absent;
        self.static_reachable |= other.static_reachable;
        self.constructor_self_escapes |= other.constructor_self_escapes;
        self.constructor_mutates_canonical_self |= other.constructor_mutates_canonical_self;
        // Conservative in the same direction as the others: one non-forwardable
        // observation is enough.
        self.surface_forwardable &= other.surface_forwardable;
    }

    /// The decision rule from the 0002b design, with the later static-storage
    /// correction folded in:
    ///
    /// ```text
    /// escapes(T) ∈ {Stored, UnknownBoundary} ∨ locally_aliased(T)
    ///   ? (mutated(T) ? (sync(T) ? SharedSync : SharedLocal) : SharedImmutable)
    ///   : Value
    /// ```
    ///
    /// where `sync(T)` is `threaded(T) ∨ static_reachable(T)`. Java statics are
    /// process-wide Rust statics, so a type reachable from static storage must
    /// use the sync handle/cell even in a single-threaded Java source.
    ///
    /// `UnknownBoundary` lands on the shared side deliberately: an unmodelled
    /// external call could retain the reference, and getting that wrong is a
    /// silent wrong answer, whereas over-sharing costs a pointer indirection.
    /// The three axes, read off the evidence.
    ///
    /// Each is an inference step, not a case in a table:
    /// reachable-from-two-places implies `shared`; mutated-after-sharing implies
    /// `interior_mutable`; reachable-from-a-static-or-a-thread implies `sync`.
    fn requires_shared_storage(&self) -> bool {
        matches!(self.escape, Escape::Stored | Escape::UnknownBoundary)
            || self.locally_aliased
            || self.borrowed_object_dispatch
            || self.constructor_self_escapes
    }

    pub fn placement(&self) -> StoragePlacement {
        let shared = self.requires_shared_storage();
        StoragePlacement::new(
            shared,
            // `SharedImmutable` must be *proved*, not merely unobserved: a
            // missed mutation gives `Rc<T>` for a type that is written through,
            // which does not compile.
            // A non-forwardable surface falls back to holding the value inline,
            // through the same `is_implemented()` path an unproved mutation
            // takes: wrong in a known and reported way rather than not compiling.
            shared && (self.mutated || self.constructor_mutates_canonical_self || !self.mutation_provably_absent || !self.surface_forwardable),
            self.threaded || self.static_reachable,
        )
    }

    /// Which pointer this type's shared handle must be.
    pub fn handle(&self) -> SharedHandle {
        if self.threaded || self.static_reachable {
            SharedHandle::Sync
        } else {
            SharedHandle::Local
        }
    }

    pub fn strategy(&self) -> StorageStrategy {
        let shared = self.requires_shared_storage();
        if !shared {
            return StorageStrategy::Value;
        }
        // `SharedImmutable` is `Rc<T>` with no `RefCell`, so it must be
        // *proved*, not merely unobserved: a missed mutation emits `cannot
        // assign to data in an Rc` and does not compile.
        if !self.mutated && !self.constructor_mutates_canonical_self && self.mutation_provably_absent && self.surface_forwardable {
            return StorageStrategy::SharedImmutable;
        }
        if self.threaded || self.static_reachable {
            StorageStrategy::SharedSync
        } else {
            StorageStrategy::SharedLocal
        }
    }
}

/// Which pointer a shared type is held behind.
///
/// Orthogonal to [`StorageStrategy`], which says *whether* and *how mutably* a
/// type is shared. This says whether the handle has to be thread-safe, and the
/// two combine: `SharedImmutable` is `Rc<T>` or `Arc<T>`, `SharedLocal` is
/// `Rc<RefCell<T>>` or `Arc<Mutex<T>>`.
///
/// `Rc` is the default because it is cheaper — a non-atomic refcount — and
/// `Arc` is selected only where it is forced, which keeps the common case out
/// of atomics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SharedHandle {
    /// `Rc` — single-threaded, not reachable from a Java `static`.
    #[default]
    Local,
    /// `Arc` — reachable from a thread entry point or from a Java `static`.
    Sync,
}

impl SharedHandle {
    pub fn join(self, other: Self) -> Self {
        self.max(other)
    }
}

/// Where a value lives, as three independent yes/no questions.
///
/// This replaces an enumerated `StorageForm` — five named rungs and a `match`
/// over the pair `(strategy, handle)`. That match was a lookup table: it listed
/// the answers instead of deriving them, so a sixth combination would have had
/// to be *remembered* rather than falling out.
///
/// The wrapping is **compositional**. Reading inside out:
///
/// ```text
/// rust_type(T) = slot( handle( cell( T ) ) )
///
///   cell(T)   = T | RefCell<T> | Mutex<T>    interior_mutable, then sync
///   handle(X) = X | Rc<X>      | Arc<X>      shared,           then sync
///   slot(Y)   = Y | &Y                       decided per slot, not per type
/// ```
///
/// `RefCell`/`Mutex` and `Rc`/`Arc` are chosen by the *same* `sync` bit, which
/// is why they always agree — that agreement was an invariant the table had to
/// maintain by hand.
///
/// Each axis is a monotone boolean, so the join is `|` per axis: adding a use
/// can only turn a `false` into a `true`, and the fixpoint terminates because
/// there are three bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoragePlacement {
    /// The value has an identity that outlives one owner: it needs a pointer.
    ///
    /// From `escape ∈ {Stored, UnknownBoundary} ∨ locally_aliased`.
    shared: bool,
    /// It is mutated *after* being shared, so the pointer needs a cell.
    ///
    /// From `mutated`, and only meaningful when `shared`.
    interior_mutable: bool,
    /// The handle must be `Send + Sync`.
    ///
    /// From `threaded ∨ static_reachable` — a Rust `static` must be `Sync`, and
    /// [0030](../claude_audits/done/0030-java-statics-are-thread-local.md) makes
    /// every Java `static` a real one, so this is reachable with no `Thread` in
    /// the program.
    sync: bool,
}

impl StoragePlacement {
    pub fn new(shared: bool, interior_mutable: bool, sync: bool) -> Self {
        Self {
            shared,
            interior_mutable,
            sync,
        }
    }

    pub fn shared(self) -> bool {
        self.shared
    }

    pub fn interior_mutable(self) -> bool {
        self.interior_mutable
    }

    pub fn sync(self) -> bool {
        self.sync
    }

    /// Join per axis. Monotone, so the plan's fixpoint terminates.
    pub fn join(self, other: Self) -> Self {
        Self::new(
            self.shared || other.shared,
            self.interior_mutable || other.interior_mutable,
            self.sync || other.sync,
        )
    }

    /// The cell a mutated shared value needs, if any.
    pub fn cell_path(self) -> Option<&'static str> {
        if !self.shared || !self.interior_mutable {
            return None;
        }
        Some(if self.sync {
            "std::sync::Mutex"
        } else {
            "std::cell::RefCell"
        })
    }

    /// The pointer a shared value is held behind, if any.
    pub fn handle_path(self) -> Option<&'static str> {
        if !self.shared {
            return None;
        }
        Some(if self.sync {
            "std::sync::Arc"
        } else {
            "std::rc::Rc"
        })
    }

    /// Applies `cell` then `handle` to a rendered inner type.
    ///
    /// The slot step (`&Y`) is *not* here: whether a position owns or borrows is
    /// a property of the slot, not of the type, and a borrowed slot stays `&T`
    /// because the handle derefs to `T`.
    pub fn wrap(self, inner: String) -> String {
        let celled = match self.cell_path() {
            Some(cell) => format!("{cell}<{inner}>"),
            None => inner,
        };
        match self.handle_path() {
            Some(handle) => format!("{handle}<{celled}>"),
            None => celled,
        }
    }

    /// Whether lowering can emit this placement today.
    ///
    /// Interior-mutable shared values are rendered as either
    /// `Rc<RefCell<T>>` or `Arc<Mutex<T>>`; lowering selects the corresponding
    /// short-lived receiver projection at each access.
    pub fn is_implemented(self) -> bool {
        true
    }
}

/// Reconcile analysis-derived storage with the representation plan.
///
/// Analysis can prove sharing after the representation plan has selected a
/// nominal carrier.  Once that proof names an implemented shared ABI it is
/// authoritative; otherwise the representation plan remains the fallback.
/// Keeping this choice here prevents signatures, expression lowering, and
/// generated trait adapters from selecting different Rust types for one Java
/// object.
pub(crate) fn effective_storage_placement(
    fact_placement: StoragePlacement,
    representation_placement: StoragePlacement,
) -> StoragePlacement {
    if fact_placement.is_implemented() && fact_placement.shared() {
        fact_placement
    } else {
        representation_placement
    }
}

// Only callers with a positively admitted native callback owner use this key.
// Keep graph nodes distinct from same-spelled parsed source declarations.
fn native_callback_owner_key(name: &str) -> String {
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    crate::stdlib::native_functional_owner(&canonical).to_owned()
}
fn native_callback_graph_key(name: &str) -> String {
    format!("@native-callback:{}", native_callback_owner_key(name))
}

/// A containment demand is narrower than a SOURCE emitter permission. Require
/// the actual selected current declaration and original producer roles, and
/// keep replacement providers outside this graph. This does not publish a
/// vtable, owning header, or a prepared namespace lease.
fn source_producer_capture_owner(
    program: &Program, facts: &FactSet, identities: &SourceStorageNames,
    target: &JavaType, origin: &str,
) -> Option<String> {
    let JavaType::Named { name, .. } = target else { return None; };
    let selected = declared_type_name(target, origin, &identities.full_inventory())?;
    let mut declarations = program.types.iter().flat_map(source_type_decl_and_nested)
        .filter(|ty| ty.name == selected);
    let declaration = declarations.next()?;
    if declarations.next().is_some() { return None; }
    let proof = crate::source_callback_erasure::SourceProducerDeclaration::capture(program, declaration)?;
    if !proof.matches_current(declaration) { return None; }
    if crate::representation::source_owner_spelling_has_selected_override(name, &selected, facts)
        || identities.aliases.iter().any(|(alias, owner)| owner.as_deref() == Some(selected.as_str())
            && crate::representation::source_owner_spelling_has_selected_override(alias, &selected, facts))
    { return None; }
    Some(selected)
}

/// One decision per source type.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoragePlan {
    types: BTreeMap<String, TypeStorageFacts>,
    native_callback_sync: BTreeSet<String>,
    source_callback_sync: BTreeSet<String>,
    source_capture_targets: std::collections::HashMap<
        (crate::facts::CaptureOrigin, crate::binding_id::BindingId), BTreeSet<String>,
    >,
    native_capture_targets: std::collections::HashMap<
        (crate::facts::CaptureOrigin, crate::binding_id::BindingId),
        BTreeSet<String>,
    >,
}

impl StoragePlan {
    pub(crate) fn source_callback_requires_sync(&self, name: &str) -> bool {
        self.source_callback_sync.contains(name)
    }
    pub(crate) fn native_callback_requires_sync(&self, name: &str) -> bool {
        self.native_callback_sync
            .contains(&native_callback_owner_key(name))
    }
    pub(crate) fn native_capture_requires_sync(
        &self,
        origin: &crate::facts::CaptureOrigin,
        binding: &crate::binding_id::BindingId,
    ) -> bool {
        // The consumer constrains native captured allocations; the retaining
        // callback may itself have either a native or a SOURCE header.
        self.source_capture_targets.get(&(origin.clone(), binding.clone()))
            .is_some_and(|targets| targets.iter().any(|target| self.source_callback_sync.contains(target)))
            || self.native_capture_targets
            .get(&(origin.clone(), binding.clone()))
            .is_some_and(|targets| {
                targets
                    .iter()
                    .any(|target| self.native_callback_requires_sync(target))
            })
    }
    pub fn facts(&self, type_name: &str) -> Option<&TypeStorageFacts> {
        self.types.get(type_name).or_else(|| {
            let emitted = crate::java_naming::rust_name_for_java_named_type(type_name);
            if let Some(facts) = self.types.get(&emitted) {
                return Some(facts);
            }
            if type_name.contains(['.', '$']) {
                return None;
            }
            let nested_suffix = format!("_{emitted}");
            let mut matches = self.types.iter().filter_map(|(candidate, facts)| {
                let candidate_emitted =
                    crate::java_naming::rust_name_for_java_named_type(candidate);
                (candidate_emitted == emitted || candidate_emitted.ends_with(&nested_suffix))
                    .then_some(facts)
            });
            let first = matches.next()?;
            matches.next().is_none().then_some(first)
        })
    }

    pub fn type_names(&self) -> impl Iterator<Item = &str> {
        self.types.keys().map(String::as_str)
    }

    pub fn insert(&mut self, type_name: String, facts: TypeStorageFacts) {
        self.types.insert(type_name, facts);
    }

    pub fn extend_from(&mut self, other: StoragePlan) {
        self.source_callback_sync.extend(other.source_callback_sync);
        for (binding, targets) in other.source_capture_targets {
            self.source_capture_targets.entry(binding).or_default().extend(targets);
        }
        self.native_callback_sync.extend(other.native_callback_sync);
        for (binding, targets) in other.native_capture_targets {
            self.native_capture_targets
                .entry(binding)
                .or_default()
                .extend(targets);
        }
        for (type_name, facts) in other.types {
            self.types
                .entry(type_name)
                .and_modify(|existing| existing.join(facts.clone()))
                .or_insert(facts);
        }
    }

    /// Which pointer `type_name`'s shared handle must be. `Local` (`Rc`) for
    /// anything unknown, which is only ever consulted for a type the plan
    /// already says is shared.
    pub fn handle(&self, type_name: &str) -> SharedHandle {
        self.facts(type_name)
            .map(TypeStorageFacts::handle)
            .unwrap_or_default()
    }

    /// Where values of `type_name` live. `Value` (all axes false) for a type
    /// the plan has never heard of, so "unknown" can never read as "shared".
    pub fn placement(&self, type_name: &str) -> StoragePlacement {
        self.facts(type_name)
            .map(TypeStorageFacts::placement)
            .unwrap_or_default()
    }

    pub fn strategy(&self, type_name: &str) -> StorageStrategy {
        self.facts(type_name)
            .map(TypeStorageFacts::strategy)
            .unwrap_or(StorageStrategy::Value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &TypeStorageFacts)> {
        self.types.iter()
    }

    /// Types the plan says need sharing. Every one is a place where lowering
    /// currently copies where Java aliased.
    pub fn shared_types(&self) -> Vec<(&String, StorageStrategy)> {
        self.types
            .iter()
            .filter_map(|(name, facts)| {
                let strategy = facts.strategy();
                strategy.is_shared().then_some((name, strategy))
            })
            .collect()
    }
}

/// Compute the plan for a program.
pub fn plan_storage_strategies(program: &Program, usage: &UsageFacts) -> StoragePlan {
    plan_storage_strategies_with_facts(program, usage, None)
}

/// Compute the plan with semantic/capture facts that are not present in usage.
pub fn plan_storage_strategies_from_facts(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
) -> StoragePlan {
    plan_storage_strategies_with_facts(program, usage, Some(facts))
}

/// Covariant source returns lend the same allocation through a parent view.
/// Seed every live variant before the ordinary capture/domain closure. This
/// requests an owning header, not a payload clone or a synchronized upgrade.
pub(crate) fn plan_storage_with_covariant_view_headers(
    program: &Program, usage: &UsageFacts, facts: &FactSet,
    headers: &BTreeSet<String>,
) -> StoragePlan {
    let requirements = headers.iter().cloned().map(|name|
        (name, StoragePlacement::new(true, false, false))).collect();
    plan_storage_strategies_with_provider_requirements(program, usage, Some(facts), &requirements, &[])
}

/// Retained native providers impose source ownership/domain obligations. Run
/// them through the same containment/capture closure as ordinary source roots.
pub(crate) fn plan_storage_with_provider_requirements(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    requirements: &BTreeMap<String, StoragePlacement>,
    instances: &[(String, JavaType)],
) -> StoragePlan {
    plan_storage_strategies_with_provider_requirements(
        program,
        usage,
        Some(facts),
        requirements,
        instances,
    )
}

fn plan_storage_strategies_with_facts(
    program: &Program,
    usage: &UsageFacts,
    facts: Option<&FactSet>,
) -> StoragePlan {
    plan_storage_strategies_with_provider_requirements(program, usage, facts, &BTreeMap::new(), &[])
}

fn plan_storage_strategies_with_provider_requirements(
    program: &Program,
    usage: &UsageFacts,
    facts: Option<&FactSet>,
    requirements: &BTreeMap<String, StoragePlacement>,
    instances: &[(String, JavaType)],
) -> StoragePlan {
    let mut types = BTreeMap::new();
    let mut declared = SourceStorageNames::new(program);
    for ty in &program.types {
        collect_declared_types(ty, &mut declared);
    }
    for name in &declared {
        types.insert(name.clone(), TypeStorageFacts::default());
    }
    fn seed_anonymous_headers(ty:&TypeDecl,types:&mut BTreeMap<String,TypeStorageFacts>){
        if ty.compiler_anonymous_origin.is_some(){
            // Every lifted anonymous construction has stable reference/class
            // identity. This is source-header placement demand, not a native
            // erased-object copy receipt or a synchronized-domain upgrade.
            if let Some(storage)=types.get_mut(&ty.name){storage.locally_aliased=true;}
        }
        for member in &ty.members{if let Member::Type(child)=member{seed_anonymous_headers(child,types);}}
    }
    for ty in &program.types{seed_anonymous_headers(ty,&mut types);}
    fn seed_coder_headers(
        ty: &TypeDecl, facts: &FactSet, types: &mut BTreeMap<String, TypeStorageFacts>,
    ) {
        if facts.native_charset_base_layouts.requires_canonical_coder_birth(ty)
            && let Some(storage) = types.get_mut(&ty.name)
        {
            // Protected super can invoke the subclass before it finishes
            // construction. Its later field writes use the same allocation.
            storage.locally_aliased = true;
            storage.constructor_mutates_canonical_self = true;
        }
        for member in &ty.members {
            if let Member::Type(child) = member {
                seed_coder_headers(child, facts, types);
            }
        }
    }
    if let Some(facts) = facts {
        for ty in &program.types {
            seed_coder_headers(ty, facts, &mut types);
        }
    }
    for (name, requirement) in requirements {
        if let Some(source) = types.get_mut(name) {
            source.borrowed_object_dispatch |= requirement.shared();
            // A retained provider can expose writes that are outside the
            // receiver's own method bodies. Keep the requested cell even
            // when the ordinary scan would prove those bodies read-only.
            source.mutation_provably_absent &= !requirement.interior_mutable();
        }
    }

    // Resolved source binders have capture-avoiding identities assigned by
    // scoped_type_parameters before usage/facts are collected. An unrelated
    // generic declaration must never remove a nominal class from this plan.
    let threaded = threaded_type_names(program, &declared);
    let static_reachable = static_reachable_type_names(program, &declared);
    let all_static_reachable = static_reachable_type_names(program, &declared.full_inventory());
    let mut interfaces = BTreeSet::new();
    for ty in &program.types {
        collect_interface_type_names(ty, &mut interfaces);
    }
    // Modeled SAM and live Iterator facades retain implementing objects just
    // as source interface objects do. Conversions can create aliases even when
    // no factory/parameter escape supplies independent sharing evidence.
    fn collect_native_interfaces(
        ty: &TypeDecl,
        program: &Program,
    declared: &SourceStorageNames,
        facts: Option<&FactSet>,
        into: &mut BTreeSet<String>,
    ) {
        for edge in ty.implements.iter().chain(ty.extends.iter()) {
            let parsed = crate::parser::parse_hierarchy_type(edge);
            let JavaType::Named { name, .. } = &parsed else {
                continue;
            };
            if source_type_decl_for_owner_context(program, &ty.name, name, declared).is_none()
                && facts.map_or_else(
                    || {
                        crate::stdlib::functional_interface_shape(name).is_some()
                            || crate::stdlib::canonical_external_receiver_type_key(name)
                                == "Iterator"
                            || crate::java_append_plan::native_appendable_bound_name(name)
                    },
                    |facts| {
                        let effective = crate::effective_facts::EffectiveFacts::new(facts);
                        effective.native_functional_carrier(&parsed).is_some()
                            || effective.native_appendable_reference_carrier(&parsed)
                            || (crate::stdlib::canonical_external_receiver_type_key(name)
                                == "Iterator"
                                && effective.native_cursor_element_type(&parsed).is_some())
                    },
                )
            {
                into.insert(name.clone());
            }
        }
        for member in &ty.members {
            match member {
                Member::Type(nested) => collect_native_interfaces(nested, program, declared, facts, into),
                Member::Field(field) => {
                    collect_native_interface_value_type(&field.ty, program, declared, facts, into)
                }
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                    collect_native_interface_value_type(&method.return_type, program, declared, facts, into);
                    for param in &method.params {
                        collect_native_interface_value_type(&param.ty, program, declared, facts, into);
                    }
                }
                Member::Constructor(constructor) => {
                    for param in &constructor.params {
                        collect_native_interface_value_type(&param.ty, program, declared, facts, into);
                    }
                }
                Member::Unsupported { .. } => {}
            }
        }
    }
    for ty in &program.types {
        collect_native_interfaces(ty, program, &declared, facts, &mut interfaces);
    }
    // Usage already indexes local/parameter bindings throughout nested bodies.
    // Native interfaces can be used without appearing on a direct source
    // inheritance edge (e.g. a source subclass of AbstractList as Iterable).
    for callable in usage.method_usages().chain(usage.constructor_usages()) {
        for binding in callable.all_binding_facts() {
            collect_native_interface_value_type(binding.java_ty(), program, &declared, facts, &mut interfaces);
        }
    }
    let interface_names = declared.with_names(interfaces.clone());
    let mut interface_value_types = source_interfaces_used_as_value_types(program, &interfaces);
    let empty_erasure_facts = FactSet::default();
    let sequence_formals=native_sequence_ingress_formals(facts.unwrap_or(&empty_erasure_facts));
    let sequence_ingress_candidates=sequence_formals.keys().map(|key|(key.member_name().to_string(),key.arity())).collect();
    let collection_context = StorageFactContext {
        program,
        erasure_facts: facts.unwrap_or(&empty_erasure_facts),
        native_ingress_index: facts.unwrap_or(&empty_erasure_facts).external_lookup_index(),
        method_binders: std::cell::RefCell::new(Vec::new()),
        sequence_ingress_candidates,
        sequence_formals,
        identity_requirements: std::cell::RefCell::new(
            crate::item_assembly::SourceReferenceIdentityRequirements::new(program),
        ),
        hash_requirements: std::cell::RefCell::new(
            crate::item_assembly::SourceReferenceRequirements::new_for_hash(program),
        ),
    };
    for ty in &program.types {
        collect_type_facts(
            ty,
            &collection_context,
            usage,
            &declared,
            &threaded,
            &mut types,
        );
    }
    if let Some(facts) = facts {
        for owner in &facts.captures.owners {
            let owner_name = match &owner.origin {
                crate::facts::CaptureOrigin::Method { type_name, .. }
                | crate::facts::CaptureOrigin::Constructor { type_name }
                | crate::facts::CaptureOrigin::Type { type_name } => type_name,
            };
            for capture in &owner.captures {
                if let Some(name) = declared_type_name(&capture.ty, owner_name, &interface_names) {
                    // Interfaces are excluded from concrete storage facts.
                    // Preserve a captured receiver's identity in its concrete
                    // implementors using the existing interface-value path.
                    interface_value_types.insert(name);
                } else if let Some(name) = declared_type_name(&capture.ty, owner_name, &declared)
                    && let Some(storage) = types.get_mut(&name)
                {
                    // Capturing a Java reference retains that same object.
                    // Payload cloning cannot implement either a lambda alias
                    // or a bound method reference, even for a read-only SAM.
                    storage.locally_aliased = true;
                }
            }
        }
    }
    mark_source_interface_implementors_as_aliasable(program, &declared, &interface_value_types, &mut types);
    mark_external_input_stream_subclasses_as_aliasable(program, &declared, &mut types);
    propagate_inherited_receiver_mutation(
        program,
        usage,
        &declared,
        collection_context.erasure_facts,
        &mut types,
    );
    mark_mutable_source_argument_aliases(usage, &declared, &mut types);
    if let Some(facts) = facts {
        collect_inner_outer_capture_storage_requirements(program, facts, &declared, &mut types);
        collect_constructor_inner_identity_requirements(program, facts, &mut types);
    }
    collect_constructor_self_publication_requirements(program, collection_context.erasure_facts, &mut types);
    // Opaque callbacks retain their captures even though no source
    // declaration exposes those fields. Include these hidden storage edges
    // in the same process-wide reachability calculation as ordinary fields.
    let mut callback_declared = declared.full_inventory();
    for ty in &program.types {
        collect_all_source_type_names(ty, &mut callback_declared);
    }
    let native_callbacks = interfaces
        .iter()
        .filter(|name| {
            let ty = JavaType::Named {
                name: (*name).clone(),
                args: Vec::new(),
            };
            crate::effective_facts::EffectiveFacts::new(collection_context.erasure_facts)
                .native_functional_carrier(&ty)
                .is_some()
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let native_callback_names = declared.with_names(native_callbacks.clone());
    callback_declared.extend(native_callbacks.iter().cloned());
    let mut callback_fields = BTreeMap::new();
    let mut callback_roots = BTreeSet::new();
    let mut native_capture_targets = std::collections::HashMap::<_, BTreeSet<String>>::new();
    let mut source_capture_targets = std::collections::HashMap::<_, BTreeSet<String>>::new();
    let mut source_callbacks = BTreeSet::new();
    for ty in &program.types {
        collect_static_reachability_edges(
            ty,
            &callback_declared,
            &mut callback_fields,
            &mut callback_roots,
        );
    }
    // An interface view retains its implementing object just as a lambda
    // retains captures. Include this hidden edge before the same transitive
    // field walk, so nested payloads use the canonical synchronized tier too.
    for ty in &program.types {
        collect_interface_implementor_storage_edges(ty, program, &declared, &interfaces, &mut callback_fields);
    }
    if let Some(facts) = facts {
        for owner in &facts.captures.owners {
            let Some(target) = &owner.target_type else {
                continue;
            };
            let origin = match &owner.origin {
                crate::facts::CaptureOrigin::Method { type_name, .. }
                | crate::facts::CaptureOrigin::Constructor { type_name }
                | crate::facts::CaptureOrigin::Type { type_name } => type_name,
            };
            // Native protocol nodes and SOURCE declaration nodes have separate
            // identities. Never canonicalize a same-spelled SOURCE owner as a
            // native callback. Both retain captures in their selected domain.
            let native = crate::effective_facts::EffectiveFacts::new(collection_context.erasure_facts)
                .native_functional_carrier(target).is_some();
            let target = if native {
                declared_type_name(target, origin, &native_callback_names)
            } else {
                source_producer_capture_owner(program, facts, &declared, target, origin)
            };
            let Some(target) = target else { continue; };
            if !native { source_callbacks.insert(target.clone()); }
            for capture in &owner.captures {
                if let Some(binding) = &capture.binding {
                    if native {
                        native_capture_targets.entry((owner.origin.clone(), binding.clone()))
                            .or_default().insert(native_callback_owner_key(&target));
                    } else {
                        source_capture_targets.entry((owner.origin.clone(), binding.clone()))
                            .or_default().insert(target.clone());
                    }
                }
                callback_fields.entry(target.clone()).or_default().extend(
                    declared_storage_type_names(&capture.ty, origin, &callback_declared),
                );
            }
        }
    }
    // Inventory membership was selected with EffectiveFacts above. Normalize
    // only those native nodes, never a source owner by its simple spelling.
    let native_nodes = native_callbacks.iter().map(|name| (name.clone(), native_callback_graph_key(name))).collect::<BTreeMap<_, _>>();
    let graph_node = |name: &str| native_nodes.get(name).cloned().unwrap_or_else(|| name.to_owned());
    let mut normalized_fields = BTreeMap::<String, Vec<String>>::new();
    for (owner, values) in callback_fields {
        normalized_fields.entry(graph_node(&owner)).or_default().extend(values.into_iter().map(|name| graph_node(&name)));
    }
    let callback_fields = normalized_fields;
    let callback_roots = callback_roots.into_iter().map(|name| graph_node(&name)).collect();
    let provider_roots: BTreeSet<_> = requirements
        .iter()
        .filter(|(_, placement)| placement.sync())
        .map(|(name, _)| name.clone())
        .collect();
    let provider_reachable = if provider_roots.is_empty() {
        BTreeSet::new()
    } else {
        let mut provider_fields = callback_fields.clone();
        add_provider_instance_storage_edges(
            program,
            instances,
            &callback_declared,
            &mut provider_fields,
        );
        storage_reachability(provider_fields, provider_roots)
    };
    let mut callback_reachable = storage_reachability(callback_fields, callback_roots);
    callback_reachable.extend(provider_reachable.iter().cloned());
    let native_callback_sync = native_callbacks
        .iter()
        .filter(|name| callback_reachable.contains(&native_callback_graph_key(name)))
        .map(|name| native_callback_owner_key(name))
        .collect();
    // A proved SOURCE owner retained by a native view uses this same SOURCE
    // interface -> implementor -> field graph; it is not a native callback
    // node or a fictitious class allocation for the interface itself.
    source_callbacks.extend(provider_reachable.iter().filter(|name| interfaces.contains(*name)).cloned());
    let source_callback_sync = source_callbacks.into_iter()
        .filter(|name| callback_reachable.contains(name)).collect();
    for (name, facts) in types.iter_mut() {
        if callback_reachable.contains(name) && !all_static_reachable.contains(name) {
            facts.threaded = true;
        }
        facts.static_reachable = static_reachable.contains(name);
        if (all_static_reachable.contains(name) || provider_reachable.contains(name))
            && source_type_has_interface_field(program, &declared, name, &interfaces)
        {
            // An interface field may hide interior mutable anonymous state.
            // A static Arc<T> would require that opaque field to be Sync;
            // holding T behind a Mutex only requires its interface to be Send.
            facts.mutation_provably_absent = false;
        }
        facts.surface_forwardable =
            type_interface_surface_is_handle_forwardable(name, program, usage);
    }
    StoragePlan {
        types,
        native_callback_sync,
        native_capture_targets,
        source_callback_sync,
        source_capture_targets,
    }
}

// A source type has one canonical storage layout across its instantiations.
// Substitute concrete generic fields/parents before the ordinary reachability
// walk. We add finite nominal edges, never recursively materialize Node<List<T>>
// instantiations, which could grow without bound for recursive generic fields.
fn add_provider_instance_storage_edges(
    program: &Program,
    instances: &[(String, JavaType)],
    declared: &SourceStorageNames,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    fn visit(
        ty: &JavaType,
        context: &str,
        program: &Program,
        declared: &SourceStorageNames,
        fields: &mut BTreeMap<String, Vec<String>>,
        seen: &mut std::collections::HashSet<(String, JavaType)>,
    ) {
        if !seen.insert((context.to_owned(), ty.clone())) { return; }
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        match &ty {
            JavaType::Named { name, args } => {
                if let Some(owner) = source_type_decl_for_owner_context(program, context, name, declared) {
                    let bindings = owner
                        .type_params
                        .iter()
                        .cloned()
                        .zip(args.iter().cloned())
                        .collect();
                    for member in &owner.members {
                        if let Member::Field(field) = member
                            && !field.modifiers.contains(&Modifier::Static)
                        {
                            let actual = crate::resolve::substitute_method_type_variables(
                                &field.ty, &bindings,
                            );
                            fields.entry(owner.name.clone()).or_default().extend(
                                declared_storage_type_names(&actual, &owner.name, declared),
                            );
                        }
                    }
                    for parent in owner.extends.iter().chain(owner.implements.iter()) {
                        let parent = crate::resolve::substitute_method_type_variables(
                            &crate::parser::parse_hierarchy_type(parent),
                            &bindings,
                        );
                        fields
                            .entry(owner.name.clone())
                            .or_default()
                            .extend(declared_storage_type_names(&parent, &owner.name, declared));
                    }
                }
                for arg in args {
                    visit(arg, context, program, declared, fields, seen);
                }
            }
            JavaType::Array(child) | JavaType::Nullable(child) => visit(child, context, program, declared, fields, seen),
            JavaType::Intersection(parts) => {
                for part in parts {
                    visit(part, context, program, declared, fields, seen);
                }
            }
            JavaType::Wildcard(Some(
                crate::java_ir::WildcardBound::Extends(child)
                | crate::java_ir::WildcardBound::Super(child),
            )) => visit(child, context, program, declared, fields, seen),
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (context, ty) in instances {
        visit(ty, context, program, declared, fields, &mut seen);
    }
    for edges in fields.values_mut() {
        edges.sort();
        edges.dedup();
    }
}

/// A source subclass converted to the platform `InputStream` facade must keep
/// the original Java object behind that facade.  Treating it as a value would
/// detach later source-typed aliases from virtual reads performed through the
/// base-class reference.
fn mark_external_input_stream_subclasses_as_aliasable(
    program: &Program,
    declared: &SourceStorageNames,
    types: &mut BTreeMap<String, TypeStorageFacts>,
) {
    fn extends_input_stream(ty: &TypeDecl, program: &Program, declared: &SourceStorageNames, seen: &mut BTreeSet<String>) -> bool {
        let Some(super_name) = ty.extends.as_deref() else {
            return false;
        };
        let canonical = crate::stdlib::canonical_external_receiver_type_key(super_name);
        if super_name.rsplit('.').next() == Some("InputStream") {
            return true;
        }
        if !seen.insert(canonical.clone()) {
            return false;
        }
        source_type_decl_for_owner_context(program, &ty.name, super_name, declared)
            .is_some_and(|super_ty| extends_input_stream(super_ty, program, declared, seen))
    }

    fn visit(ty: &TypeDecl, program: &Program, declared: &SourceStorageNames, types: &mut BTreeMap<String, TypeStorageFacts>) {
        if extends_input_stream(ty, program, declared, &mut BTreeSet::new())
            && let Some(storage) = types.get_mut(&ty.name)
        {
            storage.locally_aliased = true;
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, program, declared, types);
            }
        }
    }

    for ty in &program.types {
        visit(ty, program, declared, types);
    }
}

/// A Java interface value is a reference to its implementing object, not an
/// owned copy of that object.  The same interface reference can be copied by a
/// local assignment, an array/list operation, or a return boundary without a
/// second syntactic use of the concrete class ever appearing in the source.
///
/// Rust trait objects are currently carried in `Box<dyn Trait>`.  Making the
/// concrete implementor shared ensures that the boxed payload is an `Rc`/`Arc`
/// (and a cell when mutation requires one).  The generated forwarding impl's
/// `clone_box` then clones that handle, preserving Java identity.  Leaving an
/// implementor at `Value` would force either a deep clone or a runtime panic.
fn source_type_reaches_interface_value(
    ty: &TypeDecl,
    program: &Program,
    declared: &SourceStorageNames,
    interfaces: &BTreeSet<String>,
    seen: &mut BTreeSet<String>,
) -> bool {
    if !seen.insert(ty.name.clone()) {
        return false;
    }
    ty.implements
        .iter()
        .chain(ty.extends.iter())
        .any(|implemented| {
            let parsed = crate::parser::parse_hierarchy_type(implemented);
            let name = match &parsed {
                JavaType::Named { name, .. } | JavaType::Unknown(name) => name.as_str(),
                _ => implemented,
            };
            if let Some(super_ty) = source_type_decl_for_owner_context(program, &ty.name, name, declared) {
                return interfaces.contains(&super_ty.name)
                    || source_type_reaches_interface_value(super_ty, program, declared, interfaces, seen);
            }
            interfaces.iter().any(|interface| {
                source_type_decl_for_owner_context(program, &ty.name, interface, declared).is_none()
                    && crate::stdlib::is_known_java_platform_subtype(name, interface)
            })
        })
}

fn mark_source_interface_implementors_as_aliasable(
    program: &Program,
    declared: &SourceStorageNames,
    interfaces: &BTreeSet<String>,
    types: &mut BTreeMap<String, TypeStorageFacts>,
) {
    fn visit(
        ty: &TypeDecl,
        program: &Program,
        declared: &SourceStorageNames,
        interfaces: &BTreeSet<String>,
        types: &mut BTreeMap<String, TypeStorageFacts>,
    ) {
        if ty.kind == TypeKind::Class
            && source_type_reaches_interface_value(ty, program, declared, interfaces, &mut BTreeSet::new())
            && let Some(facts) = types.get_mut(&ty.name)
        {
            facts.locally_aliased = true;
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, program, declared, interfaces, types);
            }
        }
    }

    for ty in &program.types {
        visit(ty, program, declared, interfaces, types);
    }
}

/// Discover native SAM/Iterator value contracts, preserving source name precedence and
/// walking generic arguments (e.g. Supplier<Iterable<T>>) without enumerating
/// another list of functional-interface names.
fn collect_native_interface_value_type(
    ty: &JavaType,
    program: &Program,
    declared: &SourceStorageNames,
    facts: Option<&FactSet>,
    into: &mut BTreeSet<String>,
) {
    match ty {
        JavaType::Named { name, args } => {
            // The effective-fact authority already performs indexed source
            // precedence checks. Do not resolve every ordinary local's type
            // by traversing the whole source program again.
            if facts.map_or_else(
                || {
                    (crate::stdlib::functional_interface_shape(name).is_some()
                        || crate::stdlib::canonical_external_receiver_type_key(name) == "Iterator"
                        || crate::java_append_plan::native_appendable_bound_name(name))
                        && !source_type_decl(program, name, declared)
                            .is_some_and(|source| !name.contains('.') || source.name == *name)
                },
                |facts| {
                    let effective = crate::effective_facts::EffectiveFacts::new(facts);
                    effective.native_functional_carrier(ty).is_some()
                        || effective.native_appendable_reference_carrier(ty)
                        || (crate::stdlib::canonical_external_receiver_type_key(name) == "Iterator"
                            && effective.native_cursor_element_type(ty).is_some())
                },
            ) {
                into.insert(name.clone());
            }
            for arg in args {
                collect_native_interface_value_type(arg, program, declared, facts, into);
            }
        }
        JavaType::Nullable(element)
        | JavaType::Array(element)
        | JavaType::Wildcard(Some(
            WildcardBound::Extends(element) | WildcardBound::Super(element),
        )) => {
            collect_native_interface_value_type(element, program, declared, facts, into);
        }
        _ => {}
    }
}

fn source_interfaces_used_as_value_types(
    program: &Program,
    interfaces: &BTreeSet<String>,
) -> BTreeSet<String> {
    fn mentions(ty: &JavaType, interface: &str) -> bool {
        match ty {
            JavaType::Named { name, args } => {
                simple_name(name) == simple_name(interface)
                    || args.iter().any(|arg| mentions(arg, interface))
            }
            JavaType::Array(element) | JavaType::Nullable(element) => mentions(element, interface),
            JavaType::Wildcard(Some(
                WildcardBound::Extends(bound) | WildcardBound::Super(bound),
            )) => mentions(bound, interface),
            _ => false,
        }
    }

    fn block_mentions(block: &Block, interface: &str) -> bool {
        block
            .statements
            .iter()
            .any(|stmt| stmt_mentions(stmt, interface))
    }

    fn stmt_mentions(stmt: &Stmt, interface: &str) -> bool {
        match stmt {
            Stmt::VarDecl { ty, .. } => mentions(ty, interface),
            Stmt::EnhancedFor { var_type, body, .. } => {
                mentions(var_type, interface) || block_mentions(body, interface)
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                block_mentions(then_block, interface)
                    || else_block
                        .as_ref()
                        .is_some_and(|block| block_mentions(block, interface))
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::Block(body)
            | Stmt::LabeledBlock { body, .. } => block_mentions(body, interface),
            Stmt::For { init, body, .. } => {
                init.iter().any(|stmt| stmt_mentions(stmt, interface))
                    || block_mentions(body, interface)
            }
            Stmt::Switch { cases, .. } => cases.iter().any(|case| {
                case.statements
                    .iter()
                    .any(|stmt| stmt_mentions(stmt, interface))
            }),
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                resources.iter().any(|stmt| stmt_mentions(stmt, interface))
                    || block_mentions(body, interface)
                    || catches.iter().any(|catch| {
                        catch.types.iter().any(|ty| mentions(ty, interface))
                            || block_mentions(&catch.body, interface)
                    })
                    || finally_block
                        .as_ref()
                        .is_some_and(|block| block_mentions(block, interface))
            }
            Stmt::LocalType(local) => local.members.iter().any(|member| match member {
                Member::Field(field) => mentions(&field.ty, interface),
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                    mentions(&method.return_type, interface)
                        || method
                            .params
                            .iter()
                            .any(|param| mentions(&param.ty, interface))
                        || method
                            .body
                            .as_ref()
                            .is_some_and(|body| block_mentions(body, interface))
                }
                Member::Constructor(constructor) => {
                    constructor
                        .params
                        .iter()
                        .any(|param| mentions(&param.ty, interface))
                        || constructor
                            .body
                            .as_ref()
                            .is_some_and(|body| block_mentions(body, interface))
                }
                Member::Type(_) | Member::Unsupported { .. } => false,
            }),
            Stmt::Assign { .. }
            | Stmt::Expr(_)
            | Stmt::Return(_)
            | Stmt::Throw(_)
            | Stmt::ConstructorInvocation { .. }
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Unsupported(_) => false,
        }
    }

    fn visit(ty: &TypeDecl, interfaces: &BTreeSet<String>, used: &mut BTreeSet<String>) {
        for interface in interfaces {
            let referenced = ty.members.iter().any(|member| match member {
                Member::Field(field) => mentions(&field.ty, interface),
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                    mentions(&method.return_type, interface)
                        || method
                            .params
                            .iter()
                            .any(|param| mentions(&param.ty, interface))
                        || method
                            .body
                            .as_ref()
                            .is_some_and(|body| block_mentions(body, interface))
                }
                Member::Constructor(constructor) => {
                    constructor
                        .params
                        .iter()
                        .any(|param| mentions(&param.ty, interface))
                        || constructor
                            .body
                            .as_ref()
                            .is_some_and(|body| block_mentions(body, interface))
                }
                Member::Type(_) | Member::Unsupported { .. } => false,
            });
            if referenced {
                used.insert(interface.clone());
            }
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, interfaces, used);
            }
        }
    }

    let mut used = BTreeSet::new();
    for ty in &program.types {
        visit(ty, interfaces, &mut used);
    }
    // A view may materialize solely inside an expression, without an
    // interface-typed local/field/parameter/return declaration. In particular,
    // Object a = new Provider[]{new Counter()} must not put Counter payload
    // copies behind the array's dynamic views. This is a resolved canonical
    // program; do not reinterpret original-unit imports here.
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    fn materialized_type(
        ty: &JavaType, interfaces: &BTreeSet<String>,
        symbols: &crate::resolve::SourceSymbols, used: &mut BTreeSet<String>,
    ) {
        match ty {
            JavaType::Named { name, args } => {
                let owner = symbols.source_type_name(name);
                if symbols.has_source_type(owner) && interfaces.contains(owner) {
                    used.insert(owner.to_string());
                }
                for arg in args { materialized_type(arg, interfaces, symbols, used); }
            }
            JavaType::Nullable(element) | JavaType::Array(element)
            | JavaType::Wildcard(Some(WildcardBound::Extends(element) | WildcardBound::Super(element))) => {
                materialized_type(element, interfaces, symbols, used);
            }
            JavaType::Intersection(bounds) => {
                for bound in bounds { materialized_type(bound, interfaces, symbols, used); }
            }
            _ => {}
        }
    }
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| match expr {
        Expr::Cast { ty, .. } | Expr::New { ty, .. }
        | Expr::InstanceOf { ty, binding: Some(_), .. } => {
            materialized_type(ty, interfaces, &symbols, &mut used);
        }
        Expr::ArrayCreation { element_type, .. } => {
            materialized_type(element_type, interfaces, &symbols, &mut used);
        }
        Expr::Lambda { params, .. } => {
            for param in params {
                if let Some(ty) = &param.ty { materialized_type(ty, interfaces, &symbols, &mut used); }
            }
        }
        // An unbound instanceof and class literals only query metadata.
        // A bound instanceof above materializes a typed reference value.
        _ => {}
    });
    used
}

/// A constructor that directly or transitively constructs a non-static inner
/// class exposes `this` as that inner object's enclosing identity. The final
/// shared handle must therefore exist before the constructor body runs, just
/// as when `this` is passed to an unknown retaining boundary.
fn collect_constructor_inner_identity_requirements(
    program: &Program,
    semantic_facts: &FactSet,
    types: &mut BTreeMap<String, TypeStorageFacts>,
) {
    fn visit(
        ty: &TypeDecl,
        semantic_facts: &FactSet,
        types: &mut BTreeMap<String, TypeStorageFacts>,
    ) {
        let initializers = Block {
            statements: ty
                .members
                .iter()
                .filter_map(|member| match member {
                    Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                        field.initializer.clone().map(Stmt::Expr)
                    }
                    Member::InstanceInitializer(init) => Some(Stmt::Block(init.body().clone())),
                    _ => None,
                })
                .collect(),
        };
        let initializer_needs_identity =
            crate::inner_class_capture::block_constructs_inner_for_outer(
                &initializers,
                &ty.name,
                semantic_facts,
            ) || block_calls_inner_constructing_self_method(
                ty,
                &initializers,
                semantic_facts,
                &mut BTreeSet::new(),
            );
        let constructor_needs_identity = initializer_needs_identity
            || ty.members.iter().any(|member| {
                let Member::Constructor(ctor) = member else {
                    return false;
                };
                constructor_reaches_inner_construction(ty, ctor, semantic_facts)
            });
        if constructor_needs_identity && let Some(storage) = types.get_mut(&ty.name) {
            storage.constructor_self_escapes = true;
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, semantic_facts, types);
            }
        }
    }

    for ty in &program.types {
        visit(ty, semantic_facts, types);
    }
}

fn constructor_reaches_inner_construction(
    ty: &TypeDecl,
    ctor: &ConstructorDecl,
    facts: &FactSet,
) -> bool {
    let Some(body) = ctor.body.as_ref() else {
        return false;
    };
    if crate::inner_class_capture::block_constructs_inner_for_outer(body, &ty.name, facts) {
        return true;
    }
    block_calls_inner_constructing_self_method(ty, body, facts, &mut BTreeSet::new())
}

fn method_reaches_inner_construction(
    ty: &TypeDecl,
    method: &MethodDecl,
    facts: &FactSet,
    visiting: &mut BTreeSet<String>,
) -> bool {
    let key = crate::java_signature::source_method_rust_name(method);
    if !visiting.insert(key.clone()) {
        return false;
    }
    let result = method.body.as_ref().is_some_and(|body| {
        crate::inner_class_capture::block_constructs_inner_for_outer(body, &ty.name, facts)
            || block_calls_inner_constructing_self_method(ty, body, facts, visiting)
    });
    visiting.remove(&key);
    result
}

fn block_calls_inner_constructing_self_method(
    ty: &TypeDecl,
    block: &Block,
    facts: &FactSet,
    visiting: &mut BTreeSet<String>,
) -> bool {
    let mut found = false;
    crate::semantic_analysis::walk_block_exprs(block, &mut |expr| {
        if found {
            return;
        }
        let Expr::Call {
            receiver,
            name,
            args,
            resolved,
            ..
        } = expr
        else {
            return;
        };
        if !matches!(receiver.as_deref(), None | Some(Expr::This))
            || resolved
                .as_ref()
                .is_some_and(|resolved| resolved.kind != CallKind::Instance)
        {
            return;
        }
        let resolved_rust_name = resolved
            .as_ref()
            .map(|resolved| resolved.rust_name.as_str());
        let resolved_owner_matches = resolved.as_ref().is_none_or(|resolved| {
            crate::stdlib::canonical_external_receiver_type_key(&resolved.declaring_type)
                == crate::stdlib::canonical_external_receiver_type_key(&ty.name)
        });
        if !resolved_owner_matches {
            return;
        }
        let mut candidates = ty.members.iter().filter_map(|member| {
            let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
                return None;
            };
            if method.modifiers.contains(&Modifier::Static) || method.params.len() != args.len() {
                return None;
            }
            let rust_name = crate::java_signature::source_method_rust_name(method);
            (method.name == *name
                || resolved_rust_name.is_some_and(|resolved| resolved == rust_name))
            .then_some(method)
        });
        let Some(callee) = candidates.next() else {
            return;
        };
        if candidates.next().is_some() && resolved.is_none() {
            return;
        }
        found = method_reaches_inner_construction(ty, callee, facts, visiting);
    });
    found
}

fn propagate_inherited_receiver_mutation(
    program: &Program,
    usage: &UsageFacts,
    declared: &SourceStorageNames,
    erasure_facts: &FactSet,
    types: &mut BTreeMap<String, TypeStorageFacts>,
) {
    for subtype in declared {
        let mut owner = subtype.clone();
        let mut current = source_type_decl(program, subtype, declared).and_then(|ty| ty.extends.clone());
        let mut inherits_mutation = false;
        let mut inherits_unproven_mutation = false;
        let mut inherits_aliasing = false;
        let mut inherits_borrowed_object_dispatch = false;
        for _ in 0..64 {
            let Some(super_name) = current else {
                break;
            };
            let Some(super_ty) = source_type_decl_for_owner_context(program, &owner, &super_name, declared)
            else {
                break;
            };
            inherits_aliasing |= types.get(&super_ty.name).is_some_and(|facts| {
                facts.locally_aliased
                    || matches!(facts.escape, Escape::Stored | Escape::UnknownBoundary)
            });
            inherits_borrowed_object_dispatch |= types
                .get(&super_ty.name)
                .is_some_and(|facts| facts.borrowed_object_dispatch);
            // A write through a base-typed alias can target any subclass
            // payload. Flattened inherited fields belong to that same
            // allocation, including writes outside an instance method.
            // Constructor-only writes were excluded when collecting these
            // mutation facts, so initialization alone does not require a cell.
            inherits_mutation |= types.get(&super_ty.name).is_some_and(|facts| facts.mutated);
            inherits_unproven_mutation |= types
                .get(&super_ty.name)
                .is_some_and(|facts| !facts.mutation_provably_absent);
            if super_ty.members.iter().any(|member| {
                let (Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. })) = member else {
                    return false;
                };
                !method.modifiers.contains(&Modifier::Static)
                    && usage
                        .source_method_usage(super_ty, method)
                        .is_some_and(|method_usage| method_usage.mutates_self())
            }) {
                inherits_mutation = true;
            }
            owner = super_ty.name.clone();
            current = super_ty.extends.clone();
        }
        if let Some(facts) = types.get_mut(subtype) {
            // An aliased base reference can hold any source subclass. The
            // subclass must keep that same allocation when copied through the
            // base carrier, even when no subclass-typed local is aliased.
            facts.locally_aliased |= inherits_aliasing;
            // A protocol-only canonical carrier is not evidence of a second
            // local alias. Preserve the requirement, and its reason, through
            // the same superclass chain used for mutation/alias propagation.
            facts.borrowed_object_dispatch |= inherits_borrowed_object_dispatch;
            // Flattened subclass storage contains the superclass subobject.
            // An inherited method therefore mutates the subclass allocation,
            // even when the subclass declares no mutating method of its own.
            facts.mutated |= inherits_mutation;
            facts.mutation_provably_absent &= !inherits_unproven_mutation;
        }
        let inherited_object_dispatch = source_type_decl(program, subtype, declared).is_some_and(|decl| {
            crate::inherited_members::inherited_instance_method_refs_for_type(decl, program)
                .into_iter()
                .any(|inherited| {
                    crate::stdlib::source_method_uses_borrowed_object_dispatch(
                        inherited.declaring_ty(),
                        inherited.method(),
                        program,
                        erasure_facts,
                    ) && usage.source_method_or_alias_mutates(
                        inherited.declaring_ty(),
                        inherited.method(),
                    )
                })
        });
        if inherited_object_dispatch && let Some(facts) = types.get_mut(subtype) {
            facts.borrowed_object_dispatch = true;
        }
    }
}

/// Report every type the plan says should be shared while lowering holds it by
/// value.
///
/// This is the work queue for the representation change, and the size estimate
/// the design asks for before anything expensive starts. It is a warning, not an
/// error: the output is what it always was, and the diagnostic says what that
/// costs.
pub fn report_storage_disagreements(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    into: &mut DiagnosticBag,
) {
    let plan = plan_storage_strategies_from_facts(program, usage, facts);
    for (name, strategy) in plan.shared_types() {
        let facts = plan.facts(name).expect("shared type has facts");
        // "needs sharing" and "is still lowered by value" stopped being the same
        // statement when the handle landed: an implemented placement *is* behind
        // an `Rc`/`Arc` now, and reporting it as a copy misdescribes the thing
        // 0028's identity lowering is built on. Only the unimplemented tiers --
        // the `RefCell`/`Mutex` rungs -- are still held inline.
        let placement = facts.placement();
        if !placement.is_implemented() {
            into.warning(
                "storage_strategy_disagreement",
                format!(
                    "{name} needs {} (escape={:?}, locally_aliased={}, mutated={}, \
                     mutation_provably_absent={}, threaded={}, static_reachable={}) \
                     but is lowered by value, so an alias becomes a copy",
                    strategy.name(),
                    facts.escape,
                    facts.locally_aliased,
                    facts.mutated,
                    facts.mutation_provably_absent,
                    facts.threaded,
                    facts.static_reachable,
                ),
            );
        }
        if !type_interface_surface_is_handle_forwardable(name, program, usage) {
            into.warning(
                "storage_strategy_surface_not_forwardable",
                format!(
                    "{name} is shared, but an interface it implements has a mutating method: that \
trait lowers to `&mut self`, no `impl<T: Trait> Trait for Rc<T>` can exist, and a handle cannot \
satisfy a generic bound on it. It cannot take the shared tier until that surface is `&self`-only."
                ),
            );
        }
    }
}

/// [`interface_surface_is_handle_forwardable`] by type name.
pub fn type_interface_surface_is_handle_forwardable(
    name: &str,
    program: &Program,
    usage: &UsageFacts,
) -> bool {
    program
        .types
        .iter()
        .find(|ty| ty.name == name)
        .is_none_or(|ty| interface_surface_is_handle_forwardable(ty, program, usage))
}

/// Whether a shared handle can carry this type through the traits it implements.
///
/// A generated trait method whose Java body mutates the receiver lowers to
/// Mutable interface methods are forwarded through `Rc<RefCell<T>>` and
/// `Arc<Mutex<T>>`, so receiver mutability is no longer a precondition of the
/// sharing tier. The retained program/usage arguments document that this query
/// remains the policy boundary for future non-forwardable surfaces (notably a
/// borrowed return that would outlive a cell guard).
pub fn interface_surface_is_handle_forwardable(
    _ty: &TypeDecl,
    _program: &Program,
    _usage: &UsageFacts,
) -> bool {
    true
}

/// Types whose *values* this lattice describes.
///
/// Classes only. A Java `enum` constant is a singleton by construction — there
/// is nothing to alias and no identity question to answer — and it lowers to a
/// Rust `enum`, where a shared handle breaks `match`, derived equality and the
/// switch lowering. An `interface` has no values of its own. Including them
/// cost 27 `idiom_gaps` tests, almost all of them enum or equality tests
/// ([0002b](../claude_audits/0002b-shared-representation-design.md)).
/// Every name bound as a type parameter anywhere in the program.
fn collect_declared_types(ty: &TypeDecl, into: &mut BTreeSet<String>) {
    if matches!(ty.kind, TypeKind::Class | TypeKind::Record) {
        into.insert(ty.name.clone());
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_declared_types(nested, into);
        }
    }
}

fn collect_inner_outer_capture_storage_requirements(
    program: &Program,
    facts: &FactSet,
    declared: &SourceStorageNames,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    let outer_types: BTreeSet<String> = declared
        .iter()
        .filter_map(|inner_type| facts.captures.outer_this_type_for_type(inner_type))
        .filter_map(|outer_type| declared_type_name_from_name(outer_type, declared))
        .collect();
    for outer_type in outer_types {
        // A member class stores its enclosing instance even when no allocation
        // happens in the currently translated sources: construction can occur
        // through the public source surface. A member class is also inherited,
        // so a method declared on `Base` can execute as
        // `Child.this.new Inner()` and capture the actual child allocation.
        // Every source subtype in that family therefore needs the same
        // identity-preserving storage tier as the lexical outer declaration.
        for captured_type in source_hierarchy_family_names(program, &outer_type, declared) {
            if let Some(storage) = into.get_mut(&captured_type) {
                storage.escape = storage.escape.max(Escape::Stored);
                storage.mutated = true;
            }
        }
    }
}

/// A source interface and a native facade both retain their implementing object.
fn collect_interface_implementor_storage_edges(
    ty: &TypeDecl,
    program: &Program,
    declared: &SourceStorageNames,
    callbacks: &BTreeSet<String>,
    fields: &mut BTreeMap<String, Vec<String>>,
) {
    if ty.kind == TypeKind::Class {
        for callback in callbacks {
            if source_type_reaches_interface_value(
                ty,
                program,
                declared,
                &BTreeSet::from([callback.clone()]),
                &mut BTreeSet::new(),
            ) {
                fields
                    .entry(callback.clone())
                    .or_default()
                    .push(ty.name.clone());
            }
        }
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_interface_implementor_storage_edges(nested, program, declared, callbacks, fields);
        }
    }
}

/// Types a Java `static` field can reach, transitively through fields.
///
/// A `static` in Rust must be `Sync`, and a Java `static` is now a process-wide
/// `Mutex` ([0030](../claude_audits/done/0030-java-statics-are-thread-local.md)),
/// so anything it holds must be `Send + Sync` — and so must anything *that*
/// holds, which is why this is a closure rather than a direct check. Those types
/// get `Arc`; everything else keeps the cheaper `Rc`.
fn static_reachable_type_names(program: &Program, declared: &SourceStorageNames) -> BTreeSet<String> {
    let mut fields_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut reachable = BTreeSet::new();
    let mut interfaces = BTreeSet::new();
    for ty in &program.types {
        collect_interface_type_names(ty, &mut interfaces);
    }
    // An interface field retains its concrete Java object. Keep that edge
    // inside the ordinary reachability graph, including when the requested
    // storage inventory itself contains only concrete classes.
    let mut reachable_declared = declared.clone();
    reachable_declared.extend(interfaces.iter().cloned());
    for ty in &program.types {
        collect_static_reachability_edges(ty, &reachable_declared, &mut fields_of, &mut reachable);
        collect_interface_implementor_storage_edges(ty, program, &declared, &interfaces, &mut fields_of);
    }
    storage_reachability(fields_of, reachable)
        .into_iter()
        .filter(|name| declared.contains(name))
        .collect()
}

fn storage_reachability(
    fields_of: BTreeMap<String, Vec<String>>,
    mut reachable: BTreeSet<String>,
) -> BTreeSet<String> {
    let mut pending = reachable
        .iter()
        .cloned()
        .collect::<std::collections::VecDeque<_>>();
    while let Some(owner) = pending.pop_front() {
        for field in fields_of.get(&owner).into_iter().flatten() {
            if reachable.insert(field.clone()) {
                pending.push_back(field.clone());
            }
        }
    }
    reachable
}

pub(crate) fn statically_reachable_source_type_names(program: &Program) -> BTreeSet<String> {
    let mut declared = SourceStorageNames::new(program);
    for ty in &program.types {
        collect_all_source_type_names(ty, &mut declared);
    }
    static_reachable_type_names(program, &declared)
}

fn collect_all_source_type_names(ty: &TypeDecl, into: &mut BTreeSet<String>) {
    into.insert(ty.name.clone());
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_all_source_type_names(nested, into);
        }
    }
}

fn collect_interface_type_names(ty: &TypeDecl, into: &mut BTreeSet<String>) {
    if ty.kind == TypeKind::Interface {
        into.insert(ty.name.clone());
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_interface_type_names(nested, into);
        }
    }
}

fn source_type_has_interface_field(
    program: &Program,
    declared: &SourceStorageNames,
    name: &str,
    interfaces: &BTreeSet<String>,
) -> bool {
    fn find_type<'a>(types: &'a [TypeDecl], name: &str) -> Option<&'a TypeDecl> {
        for ty in types {
            if ty.name == name {
                return Some(ty);
            }
            for member in &ty.members {
                if let Member::Type(nested) = member
                    && let Some(found) = find_type(std::slice::from_ref(nested), name)
                {
                    return Some(found);
                }
            }
        }
        None
    }
    fn has_interface_field(
        ty: &TypeDecl,
        program: &Program,
        interfaces: &SourceStorageNames,
        declared: &SourceStorageNames,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        if !seen.insert(ty.name.clone()) {
            return false;
        }
        if ty.members.iter().any(|member| {
            matches!(member, Member::Field(field)
                if !field.modifiers.contains(&Modifier::Static)
                    && !declared_storage_type_names(&field.ty, &ty.name, interfaces).is_empty())
        }) {
            return true;
        }
        ty.extends.iter().any(|parent| {
            let parent_ty = JavaType::Named {
                name: parent.clone(),
                args: Vec::new(),
            };
            declared_type_name(&parent_ty, &ty.name, declared)
                .and_then(|resolved| find_type(&program.types, &resolved))
                .is_some_and(|parent| {
                    has_interface_field(parent, program, interfaces, declared, seen)
                })
        })
    }
    let declared = declared.full_inventory();
    find_type(&program.types, name).is_some_and(|ty| {
        has_interface_field(ty, program, &declared.with_names(interfaces.clone()), &declared, &mut BTreeSet::new())
    })
}

fn collect_static_reachability_edges(
    ty: &TypeDecl,
    declared: &SourceStorageNames,
    fields_of: &mut BTreeMap<String, Vec<String>>,
    reachable: &mut BTreeSet<String>,
) {
    if let Some(parent) = &ty.extends {
        let parent_ty = JavaType::Named {
            name: parent.clone(),
            args: Vec::new(),
        };
        let parents = declared_storage_type_names(&parent_ty, &ty.name, declared);
        for parent in &parents {
            // A reference stored as a base class can retain any admitted
            // source subtype. Its carrier must remain Send-safe when that
            // base is reachable from process-wide Java storage.
            fields_of
                .entry(parent.clone())
                .or_default()
                .push(ty.name.clone());
        }
        fields_of
            .entry(ty.name.clone())
            .or_default()
            .extend(parents);
    }
    for member in &ty.members {
        match member {
            Member::Field(field) => {
                let mut field_types = declared_storage_type_names(&field.ty, &ty.name, declared);
                if let Some(initializer) = &field.initializer {
                    collect_allocated_source_type_names(
                        initializer,
                        &ty.name,
                        declared,
                        &mut field_types,
                    );
                    field_types.sort();
                    field_types.dedup();
                }
                if field_types.is_empty() {
                    continue;
                }
                if field.modifiers.contains(&Modifier::Static) {
                    reachable.extend(field_types);
                } else {
                    fields_of
                        .entry(ty.name.clone())
                        .or_default()
                        .extend(field_types);
                }
            }
            Member::Type(nested) => {
                collect_static_reachability_edges(nested, declared, fields_of, reachable)
            }
            _ => {}
        }
    }
    // A static initializer can construct a concrete implementation through an
    // interface-typed local or collection before storing it in a static.  The
    // declared-field graph cannot see through that erasure. Conservatively
    // promote every source allocation performed during class initialization:
    // even a temporary may be retained by a call whose body is unavailable,
    // while an unnecessary Arc is semantics-preserving.
    for static_init in &ty.static_init_blocks {
        crate::semantic_analysis::walk_block_exprs(&static_init.block, &mut |expr| {
            if let Expr::New {
                ty: allocated,
                resolved,
                ..
            } = expr
            {
                let allocated = resolved
                    .as_ref()
                    .map(|resolved| &resolved.constructed_type)
                    .unwrap_or(allocated);
                if let Some(name) = declared_type_name(allocated, &ty.name, declared) {
                    reachable.insert(name);
                }
            }
        });
    }
}

fn collect_allocated_source_type_names(
    expr: &Expr,
    owner_name: &str,
    declared: &SourceStorageNames,
    into: &mut Vec<String>,
) {
    crate::semantic_analysis::walk_expr(expr, &mut |expr| {
        if let Expr::New { ty, resolved, .. } = expr {
            let allocated = resolved
                .as_ref()
                .map(|resolved| &resolved.constructed_type)
                .unwrap_or(ty);
            if let Some(name) = declared_type_name(allocated, owner_name, declared) {
                into.push(name);
            }
        }
    });
}

/// Types reachable from a thread entry point.
///
/// Conservative and shallow on purpose: `SharedSync` is sequenced last in the
/// design (after [0030](../claude_audits/done/0030-java-statics-are-thread-local.md)),
/// so this only has to be right enough to keep the tier from being reported as
/// empty when it is not.
fn threaded_type_names(program: &Program, declared: &SourceStorageNames) -> BTreeSet<String> {
    let mut threaded = BTreeSet::new();
    for ty in &program.types {
        collect_threaded(ty, declared, &mut threaded);
    }
    threaded
}

fn collect_threaded(ty: &TypeDecl, declared: &SourceStorageNames, into: &mut BTreeSet<String>) {
    let implements_thread = ty
        .implements
        .iter()
        .any(|name| matches!(simple_name(name), "Runnable" | "Callable"))
        || ty
            .extends
            .as_deref()
            .is_some_and(|name| simple_name(name) == "Thread");
    if implements_thread && declared.contains(&ty.name) {
        into.insert(ty.name.clone());
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_threaded(nested, declared, into);
        }
    }
}

/// Immutable source plus per-walk completed capability results. Deref keeps
/// existing read-only Program helpers shared without hiding mutable global
/// state or threading a cache through helpers that never query capabilities.
struct StorageFactContext<'a> {
    program: &'a Program,
    erasure_facts: &'a FactSet,
    native_ingress_index: crate::facts::ExternalFactLookupIndex<'a>,
    sequence_ingress_candidates: BTreeSet<(String,usize)>,
    sequence_formals: std::collections::HashMap<crate::facts::CallableKey,BTreeMap<usize,JavaType>>,
    method_binders: std::cell::RefCell<Vec<String>>,
    identity_requirements:
        std::cell::RefCell<crate::item_assembly::SourceReferenceIdentityRequirements<'a>>,
    hash_requirements: std::cell::RefCell<crate::item_assembly::SourceReferenceRequirements<'a>>,
}

// Exact selected callable keys and explicit arities only. Conflicting
// overload/argument facts decline a certificate; leaf aliases and a broad
// package model cannot manufacture a native CharSequence formal. Cache this
// immutable catalog once per storage pass, not once per expression.
fn native_sequence_ingress_formals(facts:&FactSet)->std::collections::HashMap<crate::facts::CallableKey,BTreeMap<usize,JavaType>> {
    let mut grouped=std::collections::HashMap::new();
    for effect in &facts.external_api_argument_effect_facts {
        if effect.arg_count.is_none(){continue;}
        let Some(key)=effect.callable_key()else{continue;};
        let slot=(key,effect.parameter_index);
        match grouped.entry(slot) {
            std::collections::hash_map::Entry::Vacant(entry)=>{entry.insert(effect.parameter_type.clone());},
            std::collections::hash_map::Entry::Occupied(mut entry)=>{
                if entry.get()!=&effect.parameter_type {entry.insert(None);}
            },
        }
    }
    let mut selected:std::collections::HashMap<_,BTreeMap<_,_>>=std::collections::HashMap::new();
    for ((key,index),ty) in grouped {
        if let Some(ty)=ty && crate::effective_facts::EffectiveFacts::new(facts).native_sequence_reference_carrier(crate::types::without_nullable(&ty)) {
            selected.entry(key).or_default().insert(index,ty);
        }
    }
    selected
}

struct StorageBinderScope<'a> { names: &'a std::cell::RefCell<Vec<String>>, previous: usize }
impl Drop for StorageBinderScope<'_> { fn drop(&mut self) { self.names.borrow_mut().truncate(self.previous); } }
impl StorageFactContext<'_> {
    fn binder_scope<'a>(&'a self, names: &[String]) -> StorageBinderScope<'a> {
        let previous=self.method_binders.borrow().len();
        self.method_binders.borrow_mut().extend(names.iter().cloned());
        StorageBinderScope {names:&self.method_binders,previous}
    }
}

impl std::ops::Deref for StorageFactContext<'_> {
    type Target = Program;
    fn deref(&self) -> &Program {
        self.program
    }
}

/// A named mutable object passed to another source callable remains reachable
/// by its caller. A value ABI that clones its payload cannot implement that
/// alias, even if the callee is known not to retain the argument after return.
/// Join this evidence after receiver/inherited mutation has been collected, so
/// declaration order does not change the storage choice. Immutable read-only
/// source arguments and fresh constructor arguments need no new cell here.
fn mark_mutable_source_argument_aliases(
    usage: &UsageFacts,
    declared: &SourceStorageNames,
    types: &mut BTreeMap<String, TypeStorageFacts>,
) {
    let mut mark = |owner: &str, method: &MethodUsageFacts| {
        for call in method.call_sites() {
            let Some(target) = call.resolved() else {
                continue;
            };
            for (index, id) in call.argument_bindings() {
                // Keep modeled content assertions such as checkNotNull(Object)
                // nonescaping. This alias obligation belongs to a typed source
                // object parameter, not every use of an object as content.
                if !target
                    .arg_target_types
                    .get(*index)
                    .is_some_and(|ty| declared_type_name(ty, owner, declared).is_some())
                {
                    continue;
                }
                let Some(binding) = method.binding_facts_for_declaration_id(id) else {
                    continue;
                };
                let Some(name) = declared_type_name(binding.java_ty(), owner, declared) else {
                    continue;
                };
                if let Some(facts) = types.get_mut(&name)
                    && (facts.mutated || !facts.mutation_provably_absent)
                {
                    facts.locally_aliased = true;
                }
            }
        }
    };
    for (key, method) in usage.method_entries() {
        mark(key.type_name(), method);
    }
    for (key, constructor) in usage.constructor_entries() {
        mark(key.type_name(), constructor);
    }
}

fn source_interface_field_crosses_call_boundary(
    owner: &TypeDecl,
    usage: &MethodUsageFacts,
    program: &Program,
    declared: &SourceStorageNames,
) -> bool {
    let source_interface = |ty: &JavaType| {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = &ty else {
            return false;
        };
        source_type_decl_for_owner_context(program, &owner.name, name, declared)
            .is_some_and(|ty| ty.kind == TypeKind::Interface)
    };
    usage.call_sites().iter().any(|call| {
        call.receiver_targets_self_field() && call.receiver_type().is_some_and(&source_interface)
            || call.argument_self_fields().iter().any(|(_, name)| {
                owner.members.iter().any(|member| matches!(member,
                    Member::Field(field)
                        if !field.modifiers.contains(&Modifier::Static)
                            && (field.name == *name || crate::parser::to_snake_case(&field.name) == *name)
                            && source_interface(&field.ty)))
            })
    })
}

/// Stable identity is a constructor producer requirement, independent of
/// whether later instance methods mutate the completed object. The scanner
/// tracks source locals, not identifier spellings such as `self` or `alias`.
#[derive(Default)]
struct ConstructorPublicationScan {
    needs_header: bool,
    writes_self: bool,
    mentions_this: bool,
    fields: BTreeSet<String>,
    self_calls: BTreeSet<(String, usize)>,
    exceptional_aliases: Option<BTreeSet<String>>,
    native_super_text_calls: BTreeSet<usize>,
}
impl ConstructorPublicationScan {
    fn expression(&mut self, expr: &Expr, locals: &mut BTreeMap<String, bool>) -> bool {
        self.record_exception_prefix(locals);
        match expr {
            Expr::This => { self.mentions_this = true; true }
            Expr::Var(name, _) => {
                if let Some(value) = locals.get(name).copied() { self.mentions_this |= value; value }
                else { self.mentions_this |= self.fields.contains(name); false }
            },
            Expr::Cast { expr, .. } => self.expression(expr, locals),
            Expr::FieldAccess(receiver, _, _) | Expr::InstanceOf { expr: receiver, .. } => {
                self.expression(receiver, locals); false
            }
            Expr::ArrayAccess(array, index) => { self.expression(array, locals); self.expression(index, locals); false }
            Expr::Binary { op: crate::java_ir::BinaryOp::Assign, left, right } => {
                self.assignment(left, right, locals)
            }
            Expr::Binary { op: crate::java_ir::BinaryOp::And | crate::java_ir::BinaryOp::Or, left, right } => {
                self.expression(left, locals); let before = locals.clone(); let mut branch = before.clone(); self.expression(right, &mut branch); Self::merge(locals, &before, &branch); false
            }
            Expr::Binary { left, right, .. } => { self.expression(left, locals); self.expression(right, locals); false }
            Expr::Unary { op, expr } => {
                if matches!(op, crate::java_ir::UnaryOp::PreInc | crate::java_ir::UnaryOp::PreDec | crate::java_ir::UnaryOp::PostInc | crate::java_ir::UnaryOp::PostDec) {
                    match expr.as_ref() {
                        Expr::Var(name, _) if !locals.contains_key(name) && self.fields.contains(name) => self.writes_self = true,
                        Expr::FieldAccess(receiver, field, _) => { let receiver_is_self = self.expression(receiver, locals); self.writes_self |= receiver_is_self && self.fields.contains(field); },
                        _ => {},
                    }
                }
                self.expression(expr, locals); false
            }
            Expr::Ternary {origin: _, condition, then_expr, else_expr } => {
                self.expression(condition, locals);
                let mut left = locals.clone(); let mut right = locals.clone();
                let a = self.expression(then_expr, &mut left); let b = self.expression(else_expr, &mut right);
                Self::merge(locals, &left, &right); a || b
            }
            Expr::Call { receiver, name, args, resolved, .. } => {
                // This invocation exposes the original receiver to virtual
                // hashCode even though `super` is not a first-class value.
                self.needs_header |= self.native_super_text_calls.contains(&(expr as *const Expr as usize));
                let receiver_is_self = receiver.as_ref().is_some_and(|r| self.expression(r, locals));
                let mut argument_is_self = false;
                for arg in args { argument_is_self |= self.expression(arg, locals); }
                let implicit_self = receiver.is_none() && resolved.as_ref().map_or_else(
                    || self.self_calls.contains(&(name.clone(), args.len())),
                    |call| call.kind == CallKind::Instance,
                );
                // A Java callee may retain this or reenter its constructor's
                // receiver. Only a possible current-this input supplies the
                // conservative reference-result alias; never the callee name.
                self.needs_header |= receiver_is_self || argument_is_self || implicit_self;
                (receiver_is_self || argument_is_self) && resolved.as_ref().is_none_or(|call| !matches!(call.return_type, JavaType::Primitive(_) | JavaType::Void))
            }
            Expr::New { qualifier, args, .. } => {
                if let Some(q) = qualifier { let retained = self.expression(q, locals); self.needs_header |= retained; }
                for arg in args { let retained = self.expression(arg, locals); self.needs_header |= retained; }
                // Anonymous-body `this` denotes the new object. Existing
                // capture analysis owns its qualified enclosing-this edges.
                false
            }
            Expr::ArrayCreation { dimensions, initializer, .. } => {
                for d in dimensions { self.expression(d, locals); }
                if let Some(items) = initializer { for item in items { let retained = self.expression(item, locals); self.needs_header |= retained; } }
                false
            }
            Expr::ArrayInitializer(items) => { for item in items { let retained = self.expression(item, locals); self.needs_header |= retained; } false }
            Expr::Lambda { params, body, ..} => {
                let mut captured = Self {
                    fields: self.fields.clone(), self_calls: self.self_calls.clone(),
                    native_super_text_calls: self.native_super_text_calls.clone(),
                    ..Self::default()
                };
                let mut scope = locals.clone(); for param in params { scope.insert(param.name.clone(), false); scope.insert(param.source_name.clone(), false); }
                match body { LambdaBody::Expr(body) => { captured.expression(body, &mut scope); }, LambdaBody::Block(body) => captured.block(body, &mut scope) }
                self.needs_header |= captured.mentions_this || captured.needs_header;
                false
            }
            Expr::MethodReference { receiver: Some(receiver), .. } => {
                let retained = self.expression(receiver, locals); self.needs_header |= retained; false
            }
            Expr::Switch { selector, cases } => {
                self.expression(selector, locals);
                let mut result = false;
                for case in cases { let mut scope = locals.clone(); result |= self.expression(&case.value, &mut scope); let before = locals.clone(); Self::merge(locals, &before, &scope); }
                result
            }
            _ => false,
        }
    }
    fn assignment(&mut self, target: &Expr, value: &Expr, locals: &mut BTreeMap<String, bool>) -> bool {
        let local = match target { Expr::Var(name, _) if locals.contains_key(name) => Some(name.clone()), _ => None };
        // Evaluate the Java place before the RHS, once. Alias rebinding by the
        // RHS must not change which owner the already evaluated place denotes.
        let stored = if local.is_some() { false } else { match target {
            Expr::Var(name, _) => { self.writes_self |= self.fields.contains(name); true },
            Expr::FieldAccess(receiver, field, _) => { let receiver_is_self = self.expression(receiver, locals); self.writes_self |= receiver_is_self && self.fields.contains(field); true },
            Expr::ArrayAccess(array, index) => { self.expression(array, locals); self.expression(index, locals); true },
            _ => { self.expression(target, locals); false },
        }};
        let value_is_self = self.expression(value, locals);
        if let Some(name) = local { locals.insert(name, value_is_self); self.record_exception_prefix(locals); }
        self.needs_header |= stored && value_is_self;
        value_is_self
    }
    fn record_exception_prefix(&mut self, locals: &BTreeMap<String, bool>) {
        if let Some(aliases) = &mut self.exceptional_aliases {
            aliases.extend(locals.iter().filter(|(_, value)| **value).map(|(name, _)| name.clone()));
        }
    }
    fn merge(target: &mut BTreeMap<String, bool>, left: &BTreeMap<String, bool>, right: &BTreeMap<String, bool>) {
        for (name, value) in target.iter_mut() { *value = left.get(name).copied().unwrap_or(*value) || right.get(name).copied().unwrap_or(*value); }
    }
    fn block(&mut self, block: &Block, locals: &mut BTreeMap<String, bool>) {
        let visible = locals.keys().cloned().collect::<BTreeSet<_>>();
        let mut scope = locals.clone();
        for stmt in &block.statements { self.statement(stmt, &mut scope); }
        for name in visible { if let Some(value) = scope.get(&name) { locals.insert(name, *value); } }
    }
    fn repeated_block(&mut self, body: &Block, locals: &mut BTreeMap<String, bool>) {
        loop { let before = locals.clone(); let mut next = before.clone(); self.block(body, &mut next); Self::merge(locals, &before, &next); if *locals == before { break; } }
    }
    fn statement(&mut self, stmt: &Stmt, locals: &mut BTreeMap<String, bool>) {
        match stmt {
            Stmt::VarDecl { name, source_name, initializer, .. } => {
                let value = initializer.as_ref().is_some_and(|e| self.expression(e, locals));
                locals.insert(name.clone(), value); if source_name != name { locals.insert(source_name.clone(), value); }
                self.record_exception_prefix(locals);
            }
            Stmt::Assign { target, value } => { self.assignment(target, value, locals); }
            Stmt::Expr(expr) | Stmt::Throw(expr) | Stmt::Return(Some(expr)) => { self.expression(expr, locals); }
            Stmt::If { condition, then_block, else_block } => {
                self.expression(condition, locals); let mut left = locals.clone(); let mut right = locals.clone();
                self.block(then_block, &mut left); if let Some(b) = else_block { self.block(b, &mut right); } Self::merge(locals, &left, &right);
            }
            Stmt::Block(body) | Stmt::LabeledBlock { body, .. } => self.block(body, locals),
            Stmt::While { condition, body, .. } => {
                loop {
                    let before = locals.clone(); let mut next = before.clone();
                    self.expression(condition, &mut next); self.block(body, &mut next);
                    Self::merge(locals, &before, &next); if *locals == before { break; }
                }
            }
            Stmt::DoWhile { condition, body, .. } => {
                loop {
                    let before = locals.clone(); let mut next = before.clone();
                    self.block(body, &mut next); self.expression(condition, &mut next);
                    Self::merge(locals, &before, &next); if *locals == before { break; }
                }
            }
            Stmt::For { init, condition, update, body, .. } => {
                let mut scope = locals.clone(); for stmt in init { self.statement(stmt, &mut scope); }
                if let Some(c) = condition { self.expression(c, &mut scope); }
                loop { let before = scope.clone(); let mut next = before.clone(); self.block(body, &mut next); for e in update { self.expression(e, &mut next); } if let Some(c) = condition { self.expression(c, &mut next); } Self::merge(&mut scope, &before, &next); if scope == before { break; } }
                let before = locals.clone(); Self::merge(locals, &before, &scope);
            }
            Stmt::EnhancedFor { var_name, source_var_name, iterable, body, .. } => {
                self.expression(iterable, locals); let mut scope = locals.clone(); scope.insert(var_name.clone(), false); scope.insert(source_var_name.clone(), false); self.repeated_block(body, &mut scope);
                let before = locals.clone(); Self::merge(locals, &before, &scope);
            }
            Stmt::Switch { selector, cases } => {
                self.expression(selector, locals); let initial = locals.clone();
                let mut fallthrough = initial.clone();
                for case in cases {
                    let mut scope = initial.clone(); Self::merge(&mut scope, &initial, &fallthrough);
                    for s in &case.statements { self.statement(s, &mut scope); }
                    let before = locals.clone(); Self::merge(locals, &before, &scope);
                    fallthrough = scope;
                }
            }
            Stmt::Try { resources, body, catches, finally_block } => {
                let initial = locals.clone();
                let outer_exceptional = self.exceptional_aliases.take();
                self.exceptional_aliases = Some(BTreeSet::new());
                self.record_exception_prefix(&initial);
                let mut scope = initial.clone();
                for r in resources { self.statement(r, &mut scope); }
                self.block(body, &mut scope); Self::merge(locals, &initial, &scope);
                let mut exceptional_entry = initial.clone();
                for name in self.exceptional_aliases.as_ref().into_iter().flatten() {
                    if let Some(value) = exceptional_entry.get_mut(name) { *value = true; }
                }
                for catch in catches {
                    let mut scope = exceptional_entry.clone(); scope.insert(catch.name.clone(), false);
                    self.block(&catch.body, &mut scope);
                    // A catch binding shadows any identically named outer value.
                    if let Some(value) = locals.get(&catch.name) { scope.insert(catch.name.clone(), *value); }
                    let before = locals.clone(); Self::merge(locals, &before, &scope);
                }
                if let Some(b) = finally_block {
                    // finally also runs on abrupt exits from every try/catch prefix.
                    for name in self.exceptional_aliases.as_ref().into_iter().flatten() {
                        if let Some(value) = locals.get_mut(name) { *value = true; }
                    }
                    self.block(b, locals);
                }
                let nested_exceptional = self.exceptional_aliases.take().unwrap_or_default();
                self.exceptional_aliases = outer_exceptional;
                if let Some(outer) = &mut self.exceptional_aliases { outer.extend(nested_exceptional); }
            }
            Stmt::ConstructorInvocation { args, .. } => { for arg in args { let retained = self.expression(arg, locals); self.needs_header |= retained; } }
            _ => {}
        }
    }
}

fn collect_constructor_self_publication_requirements(program: &Program, semantic_facts: &FactSet, types: &mut BTreeMap<String, TypeStorageFacts>) {
    // Addresses belong only to this immutable scan, never a later mutated
    // program or an independent compilation frame.
    let mut native_super_text_calls = BTreeSet::new();
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        if crate::resolve::resolved_native_object_super_text_call(expr, semantic_facts)
            || crate::native_throwable_text_operation::current_receiver_needs_owner(expr, semantic_facts) {
            native_super_text_calls.insert(expr as *const Expr as usize);
        }
    });
    fn visit(ty: &TypeDecl, program: &Program, native_super_text_calls: &BTreeSet<usize>, types: &mut BTreeMap<String, TypeStorageFacts>) {
        let mut scan = ConstructorPublicationScan {
            native_super_text_calls: native_super_text_calls.clone(),
            ..ConstructorPublicationScan::default()
        };
        for member in &ty.members {
            match member {
                Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                    scan.fields.insert(field.name.clone()); scan.fields.insert(crate::parser::to_snake_case(&field.name));
                }
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) if !method.modifiers.contains(&Modifier::Static) => {
                    scan.self_calls.insert((method.name.clone(), method.params.len()));
                    scan.self_calls.insert((crate::java_signature::source_method_rust_name(method), method.params.len()));
                }
                _ => {}
            }
        }
        for field in crate::inherited_members::inherited_instance_field_refs_for_type(ty, program) { scan.fields.insert(field.field().name.clone()); }
        for method in crate::inherited_members::inherited_instance_method_refs_for_type(ty, program) { scan.self_calls.insert((method.method().name.clone(), method.method().params.len())); }
        for member in &ty.members {
            if let Member::Field(field) = member
                && !field.modifiers.contains(&Modifier::Static)
                && let Some(value) = &field.initializer
            {
                let alias = scan.expression(value, &mut BTreeMap::new()); scan.needs_header |= alias; scan.writes_self = true;
            }
        }
        for member in &ty.members {
            if let Member::InstanceInitializer(init) = member { scan.block(init.body(), &mut BTreeMap::new()); }
        }
        for member in &ty.members {
            if let Member::Constructor(ctor) = member && let Some(body) = &ctor.body {
                let mut locals = ctor.params.iter().flat_map(|p| [(p.name.clone(), false), (p.source_name.clone(), false)]).collect();
                scan.block(body, &mut locals);
            }
        }
        if let Some(facts) = types.get_mut(&ty.name) {
            facts.constructor_self_escapes |= scan.needs_header;
            if facts.constructor_self_escapes {
                facts.escape = facts.escape.max(Escape::Stored);
                facts.constructor_mutates_canonical_self |= scan.writes_self;
            }
        }
        for member in &ty.members { if let Member::Type(nested) = member { visit(nested, program, native_super_text_calls, types); } }
    }
    for ty in &program.types { visit(ty, program, &native_super_text_calls, types); }
}

fn collect_type_facts(
    ty: &TypeDecl,
    program: &StorageFactContext<'_>,
    usage: &UsageFacts,
    declared: &SourceStorageNames,
    threaded: &BTreeSet<String>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    let _type_binders=program.binder_scope(&ty.type_params);
    let implicit_identity_body = |body: &Block| {
        let mut native_super_text = false;
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            native_super_text |= crate::resolve::resolved_native_object_super_text_call(expr, program.erasure_facts)
                || crate::native_throwable_text_operation::current_receiver_needs_owner(expr, program.erasure_facts);
        });
        native_super_text || crate::semantic_analysis::block_invokes_default_object_equals_on_this(ty, body, program)
    };
    let needs_identity_dispatch = ty.members.iter().any(|member| {
        matches!(member,
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) if method.body.as_ref().is_some_and(&implicit_identity_body))
    })
        || crate::inherited_members::inherited_instance_method_refs_for_type(ty, program)
            .into_iter()
            .any(|entry| {
                entry
                    .method()
                    .body
                    .as_ref()
                    .is_some_and(&implicit_identity_body)
            });
    if needs_identity_dispatch && let Some(facts) = into.get_mut(&ty.name) {
        facts.borrowed_object_dispatch = true;
    }
    if threaded.contains(&ty.name)
        && let Some(facts) = into.get_mut(&ty.name)
    {
        facts.threaded = true;
    }

    for member in &ty.members {
        match member {
            Member::Field(field) => {
                if let Some(value) = &field.initializer {
                    record_erased_reference_storage(
                        &field.ty,
                        value,
                        ty,
                        program,
                        declared,
                        &BTreeMap::new(),
                        into,
                    );
                }
                // A field of type T is a second place a T can be reached from.
                // The same is true for values physically stored inside an
                // array or generic field: `Cell[]` and `List<Cell>` both retain
                // `Cell` values even though the field's top-level type is not a
                // declared source class.
                for name in declared_storage_type_names(&field.ty, &ty.name, declared) {
                    if let Some(facts) = into.get_mut(&name) {
                        facts.escape = facts.escape.max(Escape::Stored);
                    }
                }
            }
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                if let Some(name) = declared_type_name(&method.return_type, &ty.name, declared)
                    && let Some(facts) = into.get_mut(&name)
                {
                    facts.escape = facts.escape.max(Escape::Returned);
                }
                // A method that writes through its receiver makes its *owner*
                // mutated. This is `mutates_self` from `usage`, already a
                // fixpoint over self-calls, so a method that mutates only by
                // delegating counts.
                if usage.source_method_or_alias_mutates(ty, method)
                    && let Some(facts) = into.get_mut(&ty.name)
                {
                    facts.mutated = true;
                    if crate::stdlib::source_method_uses_borrowed_object_dispatch(
                        ty,
                        method,
                        program,
                        program.erasure_facts,
                    ) {
                        facts.borrowed_object_dispatch = true;
                    }
                }
                if let Some(method_usage) = usage.source_method_usage(ty, method) {
                    // A source interface is held as a dynamic carrier, not
                    // necessarily an interior-mutable concrete class handle.
                    // Calling through that field or handing it to another
                    // method may require a mutable Box payload loan. Absence
                    // of direct field writes therefore does not prove that
                    // the owning receiver can use immutable Rc<T> storage.
                    // Keep the existing conservative proof rule; do not wait
                    // for late signature constraints to invalidate the layout.
                    if source_interface_field_crosses_call_boundary(ty, method_usage, program, declared)
                        && let Some(facts) = into.get_mut(&ty.name)
                    {
                        facts.mutation_provably_absent = false;
                    }
                    collect_unknown_boundary_escapes(method_usage, ty, declared, into);
                    collect_erased_cast_identity_aliases(method_usage, ty, program, declared, into);
                }
                if let Some(body) = &method.body {
                    let _method_binders=program.binder_scope(&method.type_params);
                    let mut locals = local_types_from_params(&method.params);
                    crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
                        if let Stmt::Return(Some(value)) = stmt {
                            record_erased_reference_storage(
                                &method.return_type,
                                value,
                                ty,
                                program,
                                declared,
                                &locals,
                                into,
                            );
                        }
                    });
                    collect_block_facts(body, ty, program, declared, matches!(member, Member::InstanceInitializer(_)), &mut locals, into);
                }
            }
            Member::Constructor(constructor) => {
                if let Some(constructor_usage) = usage.source_constructor_usage(ty, constructor) {
                    if constructor_usage.self_passes_unknown_boundary()
                        && let Some(facts) = into.get_mut(&ty.name)
                    {
                        facts.constructor_self_escapes = true;
                    }
                    collect_unknown_boundary_escapes(constructor_usage, ty, declared, into);
                }
                if let Some(body) = &constructor.body {
                    let _constructor_binders=program.binder_scope(&constructor.type_params);
                    let mut locals = local_types_from_params(&constructor.params);
                    collect_block_facts(body, ty, program, declared, true, &mut locals, into);
                }
            }
            Member::Type(nested) => {
                collect_type_facts(nested, program, usage, declared, threaded, into)
            }
            Member::Unsupported { .. } => {}
        }
    }
}

/// A handle handed to a call the translator cannot see through escapes.
///
/// This is the `UnknownBoundary` input the design names and the earlier pass
/// left unproduced, which biased the plan **low** — and under-sharing is a
/// silent wrong answer, while over-sharing costs a pointer indirection. An
/// unmodelled callee may retain the reference, so a value that crosses that
/// boundary must be assumed reachable from a second place.
///
/// The evidence already existed: `usage` classifies every call argument as
/// `InternalSameType`, `KnownContentRead` or `Unknown`, and a binding carries
/// its declared Java type. Nothing new had to be analysed — the same finding as
/// the rest of this design, one input later.
///
/// `ReceiverForCall` is deliberately **not** treated as an escape. Passing an
/// argument gives the callee a handle it can store; being the receiver does
/// not, and `KnownContentRead`/`InternalSameType` say the boundary is
/// understood.
fn collect_unknown_boundary_escapes(
    method_usage: &MethodUsageFacts,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    if method_usage.self_passes_unknown_boundary()
        && let Some(facts) = into.get_mut(&owner.name)
    {
        facts.escape = facts.escape.max(Escape::UnknownBoundary);
    }
    for binding in method_usage.all_binding_facts() {
        let crosses_unknown_boundary = binding.uses().iter().any(|use_site| {
            matches!(
                use_site,
                BindingUse::PassedToCall {
                    boundary: CallArgumentBoundary::Unknown,
                    ..
                }
            )
        });
        if crosses_unknown_boundary {
            for name in declared_storage_type_names(binding.java_ty(), &owner.name, declared) {
                if let Some(facts) = into.get_mut(&name) {
                    facts.escape = facts.escape.max(Escape::UnknownBoundary);
                }
            }
        }
    }
    for field_use in method_usage.field_uses() {
        let crate::usage::FieldUse::PassedToCall {
            field_name,
            boundary: CallArgumentBoundary::Unknown,
            ..
        } = field_use
        else {
            continue;
        };
        for name in field_storage_type_names(owner, field_name, declared) {
            if let Some(facts) = into.get_mut(&name) {
                facts.escape = facts.escape.max(Escape::UnknownBoundary);
            }
        }
    }
}

fn collect_erased_cast_identity_aliases(
    method_usage: &MethodUsageFacts,
    owner: &TypeDecl,
    program: &Program,
    declared: &SourceStorageNames,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    for binding in method_usage.all_binding_facts() {
        if !java_type_is_erased_object(binding.java_ty()) {
            continue;
        }
        for use_site in binding.uses() {
            let BindingUse::CastTarget { target_ty } = use_site else {
                continue;
            };
            let Some(target_name) = declared_type_name(target_ty, &owner.name, declared) else {
                continue;
            };
            for name in source_hierarchy_family_names(program, &target_name, declared) {
                if let Some(facts) = into.get_mut(&name) {
                    facts.locally_aliased = true;
                }
            }
        }
    }
}

fn java_type_is_erased_object(ty: &JavaType) -> bool {
    match ty {
        JavaType::Unknown(name) => simple_name(name) == "Object",
        JavaType::Named { name, .. } => simple_name(name) == "Object",
        _ => false,
    }
}

fn source_hierarchy_family_names(
    program: &Program,
    target_name: &str,
    declared: &SourceStorageNames,
) -> Vec<String> {
    let mut out = Vec::new();
    for name in declared {
        if name == target_name || source_subtype_reaches(program, name, target_name, declared) {
            out.push(name.clone());
        }
    }
    out
}

fn source_subtype_reaches(program: &Program, subtype: &str, target: &str, declared: &SourceStorageNames) -> bool {
    let mut current_owner = subtype.to_string();
    let mut current = source_type_decl(program, subtype, declared).and_then(|ty| ty.extends.clone());
    for _ in 0..64 {
        let Some(super_name) = current else {
            return false;
        };
        let Some(super_ty) =
            source_type_decl_for_owner_context(program, &current_owner, &super_name, declared)
        else {
            return false;
        };
        if super_ty.name == target {
            return true;
        }
        current_owner = super_ty.name.clone();
        current = super_ty.extends.clone();
    }
    false
}

fn source_type_decl<'a>(program: &'a Program, name: &str, identities: &SourceStorageNames) -> Option<&'a TypeDecl> {
    let identities = identities.full_inventory();
    let selected = declared_type_name_from_name(name, &identities)?;
    let types = program
        .types
        .iter()
        .flat_map(source_type_decl_and_nested)
        .collect::<Vec<_>>();
    unique_type_decl_match(
        &types
            .iter()
            .copied()
            .filter(|ty| ty.name == selected)
            .collect::<Vec<_>>(),
    )
    .or_else(|| {
        unique_type_decl_match(
            &types
                .iter()
                .copied()
                .filter(|ty| simple_name(&ty.name) == simple_name(name))
                .collect::<Vec<_>>(),
        )
    })
}

fn source_type_decl_for_owner_context<'a>(
    program: &'a Program,
    owner_name: &str,
    type_name: &str,
    identities: &SourceStorageNames,
) -> Option<&'a TypeDecl> {
    // Hierarchy edges retain their source generic arguments (`Base<T>`),
    // while declarations are keyed by their nominal name (`Base`). Storage
    // propagation is a per-declaration property, so traverse the erased edge
    // just as representation planning does.
    let parsed_type_name = crate::parser::parse_hierarchy_type(type_name);
    let type_name = match &parsed_type_name {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.as_str(),
        _ => type_name,
    };
    let identities = identities.full_inventory();
    let selected = declared_type_name(&JavaType::Named { name: type_name.into(), args: vec![] }, owner_name, &identities)?;
    let types = program
        .types
        .iter()
        .flat_map(source_type_decl_and_nested)
        .collect::<Vec<_>>();
    unique_type_decl_match(
        &types
            .iter()
            .copied()
            .filter(|ty| ty.name == selected)
            .collect::<Vec<_>>(),
    )
    .or_else(|| {
        unique_type_decl_match(
            &types
                .iter()
                .copied()
                .filter(|ty| {
                    simple_name(&ty.name) == simple_name(type_name)
                        && package_name(&ty.name) == package_name(owner_name)
                })
                .collect::<Vec<_>>(),
        )
    })
    .or_else(|| {
        unique_type_decl_match(
            &types
                .iter()
                .copied()
                .filter(|ty| simple_name(&ty.name) == simple_name(type_name))
                .collect::<Vec<_>>(),
        )
    })
}

fn unique_type_decl_match<'a>(matches: &[&'a TypeDecl]) -> Option<&'a TypeDecl> {
    match matches {
        [ty] => Some(*ty),
        _ => None,
    }
}

fn source_type_decl_and_nested(ty: &TypeDecl) -> Vec<&TypeDecl> {
    let mut out = vec![ty];
    for member in &ty.members {
        if let Member::Type(nested) = member {
            out.extend(source_type_decl_and_nested(nested));
        }
    }
    out
}

fn collect_block_facts(
    block: &Block,
    owner: &TypeDecl,
    program: &StorageFactContext<'_>,
    declared: &SourceStorageNames,
    in_constructor: bool,
    locals: &mut BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    for stmt in &block.statements {
        collect_stmt_facts(stmt, owner, program, declared, in_constructor, locals, into);
    }
}

/// Entering an erased reference slot retains the constructed source object.
/// A payload box is not a substitute for a canonical, cloneable Java handle.
/// Reuse this boundary rule for declarations, fields, returns, casts and calls.
fn native_sequence_source_actual_type(
    value: &Expr, owner: &TypeDecl, program: &StorageFactContext<'_>,
    declared: &SourceStorageNames, locals: &BTreeMap<String,JavaType>,
) -> Option<JavaType> {
    let actual=match value {
        Expr::New {ty,body:None,..}=>ty.clone(),
        Expr::This=>return Some(JavaType::Named {name:owner.name.clone(),args:vec![]}),
        Expr::Var(name, _)=>locals.get(name).cloned().or_else(||owner.members.iter().find_map(|m|match m { Member::Field(f) if f.name==*name=>Some(f.ty.clone()), _=>None }))?,
        Expr::Call {resolved:Some(call),..}=>{
            let returned=crate::types::without_nullable(&call.return_type);
            if let Some(decl)=source_type_decl(program,&call.declaring_type,declared)
                && let JavaType::Named {name,args}=returned
                && args.is_empty() && !name.contains('.')
                && (decl.type_params.contains(name) || decl.members.iter().any(|m|matches!(m,Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) if (method.rust_name.as_deref()==Some(call.rust_name.as_str()) || method.name==call.rust_name) && method.type_params.contains(name))))
            { return None; }
            call.return_type.clone()
        },
        Expr::FieldAccess(receiver,field, _)=>{
            let receiver_ty=if matches!(receiver.as_ref(),Expr::This) {JavaType::Named {name:owner.name.clone(),args:vec![]}}
                else if let Expr::Var(name, _)=receiver.as_ref() {
                    locals.get(name).cloned().unwrap_or_else(||JavaType::Named{name:name.clone(),args:vec![]})
                } else {native_sequence_source_actual_type(receiver,owner,program,declared,locals)?};
            let name=declared_type_name(&receiver_ty,&owner.name,declared)?;
            let decl=source_type_decl(program,&name,declared)?;
            // Unsubstituted generic field occurrences have no concrete owner
            // certificate. Generic holder transport is a separate obligation.
            if !decl.type_params.is_empty() {return None;}
            decl.members.iter().find_map(|m|match m {Member::Field(f)if f.name==*field=>Some(f.ty.clone()),_=>None})?
        },
        Expr::Binary {op:crate::java_ir::BinaryOp::Assign,right,..}=>return native_sequence_source_actual_type(right,owner,program,declared,locals),
        Expr::Cast {expr,..}=>return native_sequence_source_actual_type(expr,owner,program,declared,locals),
        _=>return None,
    };
    if storage_sequence_type_is_binder(&actual,program) {return None;}
    Some(actual)
}

fn storage_sequence_type_is_binder(ty:&JavaType,program:&StorageFactContext<'_>)->bool {
    matches!(crate::types::without_nullable(ty),JavaType::Named{name,args} if args.is_empty() && !name.contains('.') && program.method_binders.borrow().contains(name))
}

fn source_call_sequence_target_is_binder(call:&crate::java_ir::ResolvedCall,target:&JavaType,program:&StorageFactContext<'_>,declared:&SourceStorageNames)->bool {
    let JavaType::Named{name,args}=crate::types::without_nullable(target)else{return false;};
    if !args.is_empty()||name.contains('.') {return false;}
    let Some(owner)=source_type_decl(program,&call.declaring_type,declared)else{return false;};
    owner.type_params.contains(name)||owner.members.iter().any(|m|matches!(m,Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) if (crate::java_signature::source_method_rust_name(method)==call.rust_name || method.name==call.rust_name) && method.type_params.contains(name)))
}

fn record_erased_reference_storage(
    target: &JavaType,
    value: &Expr,
    owner: &TypeDecl,
    program: &StorageFactContext<'_>,
    declared: &SourceStorageNames,
    locals: &BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    let native_sequence=!storage_sequence_type_is_binder(target,program)
        && crate::effective_facts::EffectiveFacts::new(program.erasure_facts)
            .native_sequence_reference_carrier(crate::types::without_nullable(target));
    if native_sequence {
        match value {
            Expr::Ternary {then_expr,else_expr,..} => {
                for branch in [then_expr,else_expr] { record_erased_reference_storage(target,branch,owner,program,declared,locals,into); }
            },
            Expr::Cast {expr,..} => record_erased_reference_storage(target,expr,owner,program,declared,locals,into),
            _ => if let Some(actual)=native_sequence_source_actual_type(value,owner,program,declared,locals)
                && let Some(name)=declared_type_name(&actual,&owner.name,declared)
                && let Some(decl)=source_type_decl(program,&name,declared)
                && crate::java_sequence_plan::source_type_implements_native_sequence(decl,program,program.erasure_facts)
                && let Some(storage)=into.get_mut(&name)
            {
                // This reference crosses a native view ABI. Materialize its
                // one canonical Local header before constructors/signatures;
                // no result edge or new Sync demand is created here.
                storage.borrowed_object_dispatch=true;
            },
        }
        return;
    }
    if !crate::semantic_analysis::java_type_is_native_object(target,owner,program,program.erasure_facts) { return; }
    match value {
        Expr::New { ty, body: None, .. } => {
            if let Some(name) = declared_type_name(ty, &owner.name, declared)
                && let Some(storage) = into.get_mut(&name)
            {
                storage.borrowed_object_dispatch = true;
            }
        }
        Expr::Call {
            resolved: Some(call),
            ..
        } => {
            if let Some(name) = declared_type_name(&call.return_type, &owner.name, declared)
                && let Some(storage) = into.get_mut(&name)
            {
                storage.borrowed_object_dispatch = true;
            }
        }
        Expr::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            for branch in [then_expr, else_expr] {
                record_erased_reference_storage(
                    target, branch, owner, program, declared, locals, into,
                );
            }
        }
        Expr::Cast { expr, .. } => {
            record_erased_reference_storage(target, expr, owner, program, declared, locals, into);
        }
        _ => {
            if let Some(name) = handle_type_name(value, owner, declared, locals)
                && let Some(storage) = into.get_mut(&name)
            {
                storage.borrowed_object_dispatch = true;
            }
        }
    }
}

fn collect_stmt_facts(
    stmt: &Stmt,
    owner: &TypeDecl,
    program: &StorageFactContext<'_>,
    declared: &SourceStorageNames,
    in_constructor: bool,
    locals: &mut BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    match stmt {
        Stmt::VarDecl {
            ty,
            name,
            initializer,
            ..
        } => {
            if let Some(value) = initializer {
                record_erased_reference_storage(ty, value, owner, program, declared, locals, into);
            }
            // `T b = a;` where `a` is a bare handle: a second name for one
            // object. This is exactly the shape that makes lowering insert a
            // clone, which is why it is the alias signal rather than a general
            // "two references exist" query.
            if let Some(initializer) = initializer
                && expr_reuses_handle(initializer, owner, locals)
            {
                // An upcast/erased target does not change which object was
                // aliased. Preserve its concrete source carrier as well as
                // any declared target carrier; never charge Object itself.
                for name in declared_type_name(ty, &owner.name, declared)
                    .into_iter()
                    .chain(handle_type_name(initializer, owner, declared, locals))
                {
                    if let Some(facts) = into.get_mut(&name) {
                        facts.locally_aliased = true;
                    }
                }
            }
            locals.insert(name.clone(), ty.clone());
            if let Some(initializer) = initializer {
                collect_anonymous_body_facts_from_expr(
                    initializer,
                    owner,
                    program,
                    declared,
                    locals,
                    into,
                );
            }
        }
        Stmt::Assign { target, value } => {
            record_erased_reference_storage(
                &assignment_result_java_type(target, owner, locals),
                value,
                owner,
                program,
                declared,
                locals,
                into,
            );
            collect_anonymous_body_facts_from_expr(target, owner, program, declared, locals, into);
            collect_anonymous_body_facts_from_expr(value, owner, program, declared, locals, into);
            if expr_reuses_handle(value, owner, locals) {
                match target {
                    // `this.f = x` stores an alias *of `f`'s declared type*.
                    // Charging the **owner** instead — which is what this did,
                    // for want of a type environment — marked `Stored` on every
                    // class whose constructor assigns a parameter to a field,
                    // including `this.v = v` where `v` is an `int`. That is
                    // almost every class, so the escape input said "shared" for
                    // types that never leave a local
                    // ([0002b](../claude_audits/0002b-shared-representation-design.md)).
                    //
                    // The field's declared type is available right here, and it
                    // is the correct answer rather than a cheaper one.
                    Expr::FieldAccess(receiver, field_name, _)
                        if matches!(receiver.as_ref(), Expr::This) =>
                    {
                        if let Some(name) = field_type_name(owner, field_name, declared)
                            && let Some(facts) = into.get_mut(&name)
                        {
                            facts.escape = facts.escape.max(Escape::Stored);
                        }
                    }
                    // For `other.f = value`, the receiver's local type lets us
                    // charge the field's declared type.  In particular,
                    // `other.intField = value` cannot retain `value`; charging
                    // the owner here turned ordinary copies into shared
                    // storage merely because the source expression was a bare
                    // handle.
                    Expr::FieldAccess(receiver, field_name, _) => {
                        let receiver_ty = handle_type_name(receiver, owner, declared, locals)
                            .and_then(|name| source_type_decl(program, &name, declared));
                        if let Some(receiver_ty) = receiver_ty {
                            for name in field_storage_type_names(receiver_ty, field_name, declared)
                            {
                                if let Some(facts) = into.get_mut(&name) {
                                    facts.escape = facts.escape.max(Escape::Stored);
                                }
                            }
                        } else if let Some(facts) = into.get_mut(&owner.name) {
                            facts.escape = facts.escape.max(Escape::Stored);
                        }
                    }
                    // Charge a retained source reference to its actual type.
                    // Assignment results may be fresh at their inner store,
                    // but this outer store creates another reference to it.
                    Expr::ArrayAccess(..) => {
                        let retained = handle_type_name(value, owner, declared, locals)
                            .unwrap_or_else(|| owner.name.clone());
                        if let Some(facts) = into.get_mut(&retained) {
                            facts.escape = facts.escape.max(Escape::Stored);
                        }
                    }
                    _ => {}
                }
            }
            // A field write inside a *constructor* is not mutation in this
            // lattice's sense. `mutated` distinguishes `SharedImmutable`
            // (`Rc<T>`) from `SharedLocal` (`Rc<RefCell<T>>`), and the question
            // it asks is whether a value is mutated **after being shared** —
            // construction necessarily precedes any alias to the object.
            //
            // Counting it moved exactly the population the design expects to
            // find in `SharedImmutable` ("value objects, keys, strings") into
            // the harder tier: a `final`-field class whose only writes are
            // `this.v = v` was reported `SharedLocal`
            // ([0002b](../claude_audits/0002b-shared-representation-design.md)).
            if let Expr::FieldAccess(receiver, _, _) = target
                && !(in_constructor && matches!(receiver.as_ref(), Expr::This))
            {
                record_receiver_mutation(receiver, owner, declared, locals, into);
            }
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
            ..
        } => {
            collect_anonymous_body_facts_from_expr(
                condition, owner, program, declared, locals, into,
            );
            let mut then_locals = locals.clone();
            collect_block_facts(
                then_block,
                owner,
                program,
                declared,
                in_constructor,
                &mut then_locals,
                into,
            );
            if let Some(else_block) = else_block {
                let mut else_locals = locals.clone();
                collect_block_facts(
                    else_block,
                    owner,
                    program,
                    declared,
                    in_constructor,
                    &mut else_locals,
                    into,
                );
            }
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            let mut nested_locals = locals.clone();
            for init_stmt in init {
                collect_stmt_facts(
                    init_stmt,
                    owner,
                    program,
                    declared,
                    in_constructor,
                    &mut nested_locals,
                    into,
                );
            }
            for expr in condition.iter().chain(update.iter()) {
                collect_anonymous_body_facts_from_expr(
                    expr,
                    owner,
                    program,
                    declared,
                    &nested_locals,
                    into,
                );
            }
            collect_block_facts(
                body,
                owner,
                program,
                declared,
                in_constructor,
                &mut nested_locals,
                into,
            )
        }
        Stmt::EnhancedFor {
            var_type,
            var_name,
            body,
            ..
        } => {
            // Each iteration gives the loop variable another reference to the
            // element, while the array/collection keeps its original reference.
            // Cloning an inline source object here would lose member writes and
            // reference identity; select a shared carrier for its source type.
            if let Some(name) = declared_type_name(var_type, &owner.name, declared)
                && let Some(facts) = into.get_mut(&name)
            {
                facts.locally_aliased = true;
            }
            let mut nested_locals = locals.clone();
            nested_locals.insert(var_name.clone(), var_type.clone());
            collect_block_facts(
                body,
                owner,
                program,
                declared,
                in_constructor,
                &mut nested_locals,
                into,
            )
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::Block(body)
        | Stmt::LabeledBlock { body, .. } => {
            if let Stmt::While { condition, .. } | Stmt::DoWhile { condition, .. } = stmt {
                collect_anonymous_body_facts_from_expr(
                    condition, owner, program, declared, locals, into,
                );
            }
            let mut nested_locals = locals.clone();
            collect_block_facts(
                body,
                owner,
                program,
                declared,
                in_constructor,
                &mut nested_locals,
                into,
            )
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                collect_stmt_facts(
                    resource,
                    owner,
                    program,
                    declared,
                    in_constructor,
                    locals,
                    into,
                );
            }
            let mut body_locals = locals.clone();
            collect_block_facts(
                body,
                owner,
                program,
                declared,
                in_constructor,
                &mut body_locals,
                into,
            );
            for catch in catches {
                let mut catch_locals = locals.clone();
                collect_block_facts(
                    &catch.body,
                    owner,
                    program,
                    declared,
                    in_constructor,
                    &mut catch_locals,
                    into,
                );
            }
            if let Some(finally_block) = finally_block {
                let mut finally_locals = locals.clone();
                collect_block_facts(
                    finally_block,
                    owner,
                    program,
                    declared,
                    in_constructor,
                    &mut finally_locals,
                    into,
                );
            }
        }
        Stmt::Switch { cases, .. } => {
            for case in cases {
                let mut case_locals = locals.clone();
                for stmt in &case.statements {
                    collect_stmt_facts(
                        stmt,
                        owner,
                        program,
                        declared,
                        in_constructor,
                        &mut case_locals,
                        into,
                    );
                }
            }
        }
        Stmt::Return(Some(expr)) => {
            // Returning an existing reference can leave both caller and
            // callee referring to the same object. Unlike a fresh constructor
            // result, it is not merely a value moving out of the method.
            // Reuse the same bare-handle/type proof as local aliasing; this
            // includes `return this` without a method-name special case.
            if expr_reuses_handle(expr, owner, locals)
                && let Some(name) = handle_type_name(expr, owner, declared, locals)
                && let Some(facts) = into.get_mut(&name)
            {
                facts.locally_aliased = true;
            }
            collect_anonymous_body_facts_from_expr(expr, owner, program, declared, locals, into);
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            collect_anonymous_body_facts_from_expr(expr, owner, program, declared, locals, into);
        }
        _ => {}
    }
}

fn record_receiver_mutation(
    receiver: &Expr,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    locals: &BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    if let Some(name) = handle_type_name(receiver, owner, declared, locals) {
        if let Some(facts) = into.get_mut(&name) {
            facts.mutated = true;
        }
    } else {
        // An untyped receiver (including an inferred lambda parameter) is
        // still a mutation of something. Absence of mutation is not proved;
        // choosing Rc<T> here would make the eventual field write invalid.
        for facts in into.values_mut() {
            facts.mutation_provably_absent = false;
        }
    }
}

/// Assignments evaluated while constructing an argument cannot introduce a
/// new local scope. `Expr::Var` carries a spelling, so resolve that spelling in
/// the caller's lexical local frame and never descend into another callable.
fn argument_rebinds_local(expr: &Expr, local: &str) -> bool {
    let child = |expr: &Expr| argument_rebinds_local(expr, local);
    match expr {
        Expr::Binary { op, left, right } => {
            (*op == crate::java_ir::BinaryOp::Assign
                && matches!(left.as_ref(), Expr::Var(name, _) if name == local))
                || child(left)
                || child(right)
        }
        Expr::FieldAccess(receiver, _, _) | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. } | Expr::InstanceOf { expr: receiver, .. } => child(receiver),
        Expr::ArrayAccess(array, index) => child(array) || child(index),
        Expr::ArrayCreation { dimensions, initializer, .. } => {
            dimensions.iter().any(child)
                || initializer.iter().flatten().any(child)
        }
        Expr::ArrayInitializer(values) => values.iter().any(child),
        Expr::Ternary {origin: _, condition, then_expr, else_expr } => {
            child(condition) || child(then_expr) || child(else_expr)
        }
        Expr::Switch { selector, cases } => child(selector) || cases.iter().any(|case| child(&case.value)),
        Expr::Call { receiver, args, .. } => {
            receiver.as_deref().is_some_and(child) || args.iter().any(child)
        }
        Expr::New { qualifier, args, .. } => {
            qualifier.as_deref().is_some_and(child) || args.iter().any(child)
        }
        // Capturing a method-reference receiver evaluates that expression,
        // whereas a lambda or anonymous method body executes at another call.
        Expr::MethodReference { receiver, .. } => receiver.as_deref().is_some_and(child),
        Expr::Lambda { .. } | Expr::Literal(_) | Expr::Var(_, _) | Expr::This | Expr::Super
        | Expr::ClassLiteral(_, _) | Expr::Unsupported { .. } | Expr::Raw(_) => false,
    }
}

/// Anonymous class bodies execute after their enclosing method has constructed
/// aliases. Their field writes must therefore contribute mutation facts for
/// captured handles; otherwise the outer type is incorrectly planned as
/// `Rc<T>` instead of `Rc<RefCell<T>>`.
fn collect_anonymous_body_facts_from_expr(
    expr: &Expr,
    owner: &TypeDecl,
    program: &StorageFactContext<'_>,
    declared: &SourceStorageNames,
    locals: &BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
        && args.is_empty()
        && matches!(name.as_str(), "hashCode" | "hash_code")
        && !matches!(receiver.as_ref(), Expr::Super)
        && let Some(name) = handle_type_name(receiver, owner, declared, locals)
    {
        for family in source_hierarchy_family_names(program, &name, declared) {
            if let Some(storage) = into.get_mut(&family) {
                storage.locally_aliased = true;
            }
        }
    }
    if let Expr::Call {
        receiver, resolved, name, args, ..
    } = expr
    {
        let mut env = crate::types::TypeEnv::new();
        for (name, ty) in locals {
            env.insert_local(name.clone(), ty.clone());
        }
        for member in &owner.members {
            if let Member::Field(field) = member {
                env.insert_field(field.name.clone(), field.ty.clone());
            }
        }
        if let Some(receiver)=receiver.as_deref()
            && program.sequence_ingress_candidates.contains(&(name.clone(),args.len()))
            && !crate::effective_facts::EffectiveFacts::new(program.erasure_facts)
                .has_parsed_source_definition(&crate::types::infer_expr_type(receiver,&env))
            && let Some(abi)=crate::call_plan::facade_abi_for_receiver_call(receiver,name,args,program.erasure_facts,&program.native_ingress_index,&env)
        {
            for (index,argument) in args.iter().enumerate() {
                if let Some(target)=program.sequence_formals.get(&abi.key).and_then(|parameters|parameters.get(&index))
                    && crate::effective_facts::EffectiveFacts::new(program.erasure_facts).native_sequence_reference_carrier(crate::types::without_nullable(target))
                { record_erased_reference_storage(target,argument,owner,program,declared,locals,into); }
            }
        }
        if let Some(append) =
            crate::java_append_plan::plan_object_append(expr, &env, program.erasure_facts)
        {
            let argument_ty = crate::types::infer_expr_type(append.argument, &env);
            for name in declared_storage_type_names(&argument_ty, &owner.name, declared) {
                for family in source_hierarchy_family_names(program, &name, declared) {
                    if let Some(storage) = into.get_mut(&family) {
                        storage.locally_aliased = true;
                    }
                }
            }
        }
        if let Some(call) = resolved {
            let receiver_type = receiver
                .as_ref()
                .map(|receiver| crate::types::infer_expr_type(receiver, &env));
            let relevant =
                |ty: &JavaType| !declared_storage_type_names(ty, &owner.name, declared).is_empty();
            let mut required_types = program
                .identity_requirements
                .borrow_mut()
                .types_for_call_matching(call, receiver_type.as_ref(), &relevant);
            required_types.extend(
                program
                    .hash_requirements
                    .borrow_mut()
                    .types_for_call_matching(call, receiver_type.as_ref(), relevant),
            );
            for ty in required_types {
                for name in declared_storage_type_names(&ty, &owner.name, declared) {
                    for family in source_hierarchy_family_names(program, &name, declared) {
                        if let Some(storage) = into.get_mut(&family) {
                            storage.locally_aliased = true;
                        }
                    }
                }
            }
        }
    }
    match expr {
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign,
            left,
            right,
        } => {
            // An assignment expression has the same alias and mutation
            // effects as an assignment statement, even inside a lambda.
            collect_stmt_facts(
                &Stmt::Assign {
                    target: left.as_ref().clone(),
                    value: right.as_ref().clone(),
                },
                owner,
                program,
                declared,
                false,
                &mut locals.clone(),
                into,
            );
        }
        Expr::Unary {
            op:
                crate::java_ir::UnaryOp::PreInc
                | crate::java_ir::UnaryOp::PreDec
                | crate::java_ir::UnaryOp::PostInc
                | crate::java_ir::UnaryOp::PostDec,
            expr,
        } => {
            if let Expr::FieldAccess(receiver, _, _) = expr.as_ref() {
                record_receiver_mutation(receiver, owner, declared, locals, into);
            }
            collect_anonymous_body_facts_from_expr(expr, owner, program, declared, locals, into);
        }
        Expr::Cast { ty, expr, .. } => {
            record_erased_reference_storage(ty, expr, owner, program, declared, locals, into);
            collect_anonymous_body_facts_from_expr(expr, owner, program, declared, locals, into);
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::Unary { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            collect_anonymous_body_facts_from_expr(receiver, owner, program, declared, locals, into)
        }
        Expr::ArrayAccess(array, index) => {
            collect_anonymous_body_facts_from_expr(array, owner, program, declared, locals, into);
            collect_anonymous_body_facts_from_expr(index, owner, program, declared, locals, into);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions {
                collect_anonymous_body_facts_from_expr(
                    dimension, owner, program, declared, locals, into,
                );
            }
            if let Some(initializer) = initializer {
                for item in initializer {
                    collect_anonymous_body_facts_from_expr(
                        item, owner, program, declared, locals, into,
                    );
                }
            }
        }
        Expr::ArrayInitializer(items) => {
            for item in items {
                collect_anonymous_body_facts_from_expr(
                    item, owner, program, declared, locals, into,
                );
            }
        }
        Expr::Binary { op, left, right } => {
            if matches!(
                op,
                crate::java_ir::BinaryOp::Eq | crate::java_ir::BinaryOp::Ne
            ) && !matches!(left.as_ref(), Expr::Literal(crate::java_ir::Literal::Null))
                && !matches!(right.as_ref(), Expr::Literal(crate::java_ir::Literal::Null))
            {
                // Even two fresh factory results with equal fields have
                // distinct Java identities. Their comparison requires the
                // canonical reference carrier without a separate alias use.
                // Null tests observe presence only; enums already have their
                // canonical constant identity in the enum representation.
                for operand in [left.as_ref(), right.as_ref()] {
                    let name = handle_type_name(operand, owner, declared, locals).or_else(|| {
                        declared_type_name(
                            &assignment_result_java_type(operand, owner, locals),
                            &owner.name,
                            declared,
                        )
                    });
                    if let Some(name) = name
                        && source_type_decl(program, &name, declared)
                            .is_some_and(|ty| ty.kind != crate::java_ir::TypeKind::Enum)
                    {
                        for family in source_hierarchy_family_names(program, &name, declared) {
                            if let Some(storage) = into.get_mut(&family) {
                                storage.locally_aliased = true;
                            }
                        }
                    }
                }
            }
            collect_anonymous_body_facts_from_expr(left, owner, program, declared, locals, into);
            collect_anonymous_body_facts_from_expr(right, owner, program, declared, locals, into);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            for child in [condition, then_expr, else_expr] {
                collect_anonymous_body_facts_from_expr(
                    child, owner, program, declared, locals, into,
                );
            }
        }
        Expr::Switch { selector, cases } => {
            collect_anonymous_body_facts_from_expr(
                selector, owner, program, declared, locals, into,
            );
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(label) = label {
                        collect_anonymous_body_facts_from_expr(
                            label, owner, program, declared, locals, into,
                        );
                    }
                }
                collect_anonymous_body_facts_from_expr(
                    &case.value,
                    owner,
                    program,
                    declared,
                    locals,
                    into,
                );
            }
        }
        Expr::Call {
            receiver,
            args,
            resolved,
            ..
        } => {
            if let Some(call) = resolved {
                if call.kind == CallKind::Instance
                    && source_type_decl(program, &call.declaring_type, declared).is_some()
                    && let Some(Expr::Var(local, _)) = receiver.as_deref()
                    && locals.contains_key(local)
                    && args.iter().any(|arg| argument_rebinds_local(arg, local))
                    && let Some(name) = handle_type_name(receiver.as_deref().unwrap(), owner, declared, locals)
                {
                    // Java retains the old receiver before argument writes
                    // replace its local. This temporary alias needs the same
                    // canonical handle as an explicit `Cell old = current`.
                    for family in source_hierarchy_family_names(program, &name, declared) {
                        if let Some(storage) = into.get_mut(&family) {
                            storage.locally_aliased = true;
                        }
                    }
                }
                for (argument, target) in args.iter().zip(&call.arg_target_types) {
                    if crate::effective_facts::EffectiveFacts::new(program.erasure_facts).native_sequence_reference_carrier(crate::types::without_nullable(target))
                        && source_call_sequence_target_is_binder(call,target,program,declared) {continue;}
                    record_erased_reference_storage(
                        target, argument, owner, program, declared, locals, into,
                    );
                }
            }
            if let Some(receiver) = receiver {
                collect_anonymous_body_facts_from_expr(
                    receiver, owner, program, declared, locals, into,
                );
            }
            for arg in args {
                collect_anonymous_body_facts_from_expr(arg, owner, program, declared, locals, into);
            }
        }
        Expr::New {
            qualifier,
            args,
            body,
            resolved,
            ..
        } => {
            if let Some(call) = resolved {
                for (argument, target) in args.iter().zip(call.params.iter().map(|param| &param.ty))
                {
                    record_erased_reference_storage(
                        target, argument, owner, program, declared, locals, into,
                    );
                }
            }
            if let Some(qualifier) = qualifier {
                collect_anonymous_body_facts_from_expr(
                    qualifier, owner, program, declared, locals, into,
                );
            }
            for arg in args {
                collect_anonymous_body_facts_from_expr(arg, owner, program, declared, locals, into);
            }
            if let Some(body) = body {
                // Anonymous instance fields outlive construction just as
                // captured locals do.  In particular, `new I() { T f = x;
                // ... }` retains the *same* `T` object as `x`, rather than a
                // value copy.  The field initializer is not part of a method
                // body, so the capture walk below cannot see it.  Charge a
                // bare-handle initializer to the field's declared type here
                // before signature and slot planning choose whether `x` is a
                // shared handle.
                for member in body {
                    if let Member::Field(field) = member {
                        if let Some(initializer) = &field.initializer {
                            collect_anonymous_body_facts_from_expr(
                                initializer,
                                owner,
                                program,
                                declared,
                                locals,
                                into,
                            );
                            if expr_reuses_handle(initializer, owner, locals)
                                && let Some(name) =
                                    declared_type_name(&field.ty, &owner.name, declared)
                                && let Some(facts) = into.get_mut(&name)
                            {
                                facts.escape = facts.escape.max(Escape::Stored);
                            }
                        }
                    }
                }
                mark_anonymous_field_member_mutations(body, owner, declared, into);
                // An anonymous object retains every enclosing local its
                // methods read.  This is an alias even when the object has no
                // Java field declaration for it: lowering materializes the
                // capture as a Rust adapter field.  Mark it before lowering
                // chooses that field's shape, otherwise `capture.clone()` is
                // a clone of the source struct rather than a second Java
                // handle (0002/0002b).
                mark_anonymous_capture_aliases(body, owner, declared, locals, into);
                for member in body {
                    if let Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) = member
                        && let Some(body) = &method.body
                    {
                        let _method_binders=program.binder_scope(&method.type_params);
                        let mut closure_locals = locals.clone();
                        closure_locals.extend(local_types_from_params(&method.params));
                        collect_block_facts(
                            body,
                            owner,
                            program,
                            declared,
                            false,
                            &mut closure_locals,
                            into,
                        );
                    }
                }
            }
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => {
                collect_anonymous_body_facts_from_expr(expr, owner, program, declared, locals, into)
            }
            LambdaBody::Block(block) => {
                let mut closure_locals = locals.clone();
                collect_block_facts(
                    block,
                    owner,
                    program,
                    declared,
                    false,
                    &mut closure_locals,
                    into,
                );
            }
        },
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

/// Anonymous instance fields do not belong to the enclosing source class, so
/// the ordinary assignment walk cannot recover the type of
/// `this.retained.member`.  A direct write through one of those fields still
/// mutates the retained declared-class object after construction.
fn mark_anonymous_field_member_mutations(
    members: &[Member],
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    let fields = members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                declared_type_name(&field.ty, &owner.name, declared)
                    .map(|type_name| (crate::parser::to_snake_case(&field.name), type_name))
            }
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    fn visit_block(
        block: &Block,
        fields: &BTreeMap<String, String>,
        into: &mut BTreeMap<String, TypeStorageFacts>,
    ) {
        for statement in &block.statements {
            match statement {
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    visit_block(then_block, fields, into);
                    if let Some(else_block) = else_block {
                        visit_block(else_block, fields, into);
                    }
                }
                Stmt::While { body, .. }
                | Stmt::DoWhile { body, .. }
                | Stmt::Block(body)
                | Stmt::LabeledBlock { body, .. } => visit_block(body, fields, into),
                Stmt::For { init, body, .. } => {
                    visit_block(
                        &Block {
                            statements: init.clone(),
                        },
                        fields,
                        into,
                    );
                    visit_block(body, fields, into);
                }
                Stmt::EnhancedFor { body, .. } => visit_block(body, fields, into),
                _ => {}
            }
            let Stmt::Assign {
                target: Expr::FieldAccess(receiver, _, _),
                ..
            } = statement
            else {
                continue;
            };
            let Expr::FieldAccess(this, field, _) = receiver.as_ref() else {
                continue;
            };
            if matches!(this.as_ref(), Expr::This)
                && let Some(type_name) = fields.get(&crate::parser::to_snake_case(field))
                && let Some(facts) = into.get_mut(type_name)
            {
                facts.mutated = true;
            }
        }
    }
    for method in members.iter().filter_map(|member| match member {
        Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => method.body.as_ref(),
        _ => None,
    }) {
        visit_block(method, &fields, into);
    }
}

/// Mark declared-class locals retained by an anonymous object's methods as
/// aliases.  The separate lexical scope is important: a method parameter or a
/// local declared in the anonymous method must not be mistaken for an outer
/// capture with the same source name.
fn mark_anonymous_capture_aliases(
    members: &[Member],
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    outer_locals: &BTreeMap<String, JavaType>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    for member in members {
        if let Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) = member
            && let Some(body) = &method.body
        {
            let mut bound = method
                .params
                .iter()
                .map(|param| param.name.clone())
                .collect::<BTreeSet<_>>();
            mark_captures_in_block(body, owner, declared, outer_locals, &mut bound, into);
        }
    }
}

fn mark_captured_local(
    name: &str,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    outer_locals: &BTreeMap<String, JavaType>,
    bound: &BTreeSet<String>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    if !bound.contains(name)
        && let Some(ty) = outer_locals.get(name)
        && let Some(type_name) = declared_type_name(ty, &owner.name, declared)
        && let Some(facts) = into.get_mut(&type_name)
    {
        facts.locally_aliased = true;
    }
}

fn mark_captures_in_block(
    block: &Block,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    outer_locals: &BTreeMap<String, JavaType>,
    bound: &mut BTreeSet<String>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    for stmt in &block.statements {
        mark_captures_in_stmt(stmt, owner, declared, outer_locals, bound, into);
    }
}

fn mark_captures_in_stmt(
    stmt: &Stmt,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    outer_locals: &BTreeMap<String, JavaType>,
    bound: &mut BTreeSet<String>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    match stmt {
        Stmt::VarDecl {
            name, initializer, ..
        } => {
            if let Some(initializer) = initializer {
                mark_captures_in_expr(initializer, owner, declared, outer_locals, bound, into);
            }
            bound.insert(name.clone());
        }
        Stmt::Assign { target, value } => {
            mark_captures_in_expr(target, owner, declared, outer_locals, bound, into);
            mark_captures_in_expr(value, owner, declared, outer_locals, bound, into);
        }
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) | Stmt::Throw(expr) => {
            mark_captures_in_expr(expr, owner, declared, outer_locals, bound, into);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            mark_captures_in_expr(condition, owner, declared, outer_locals, bound, into);
            mark_captures_in_block(
                then_block,
                owner,
                declared,
                outer_locals,
                &mut bound.clone(),
                into,
            );
            if let Some(else_block) = else_block {
                mark_captures_in_block(
                    else_block,
                    owner,
                    declared,
                    outer_locals,
                    &mut bound.clone(),
                    into,
                );
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            mark_captures_in_expr(condition, owner, declared, outer_locals, bound, into);
            mark_captures_in_block(
                body,
                owner,
                declared,
                outer_locals,
                &mut bound.clone(),
                into,
            );
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            let mut loop_bound = bound.clone();
            for init in init {
                mark_captures_in_stmt(init, owner, declared, outer_locals, &mut loop_bound, into);
            }
            if let Some(condition) = condition {
                mark_captures_in_expr(condition, owner, declared, outer_locals, &loop_bound, into);
            }
            for update in update {
                mark_captures_in_expr(update, owner, declared, outer_locals, &loop_bound, into);
            }
            mark_captures_in_block(body, owner, declared, outer_locals, &mut loop_bound, into);
        }
        Stmt::EnhancedFor {
            var_name,
            iterable,
            body,
            ..
        } => {
            mark_captures_in_expr(iterable, owner, declared, outer_locals, bound, into);
            let mut loop_bound = bound.clone();
            loop_bound.insert(var_name.clone());
            mark_captures_in_block(body, owner, declared, outer_locals, &mut loop_bound, into);
        }
        Stmt::Switch { selector, cases } => {
            mark_captures_in_expr(selector, owner, declared, outer_locals, bound, into);
            for case in cases {
                let mut case_bound = bound.clone();
                for label in &case.labels {
                    if let SwitchLabel::Expr(label) = label {
                        mark_captures_in_expr(
                            label,
                            owner,
                            declared,
                            outer_locals,
                            &case_bound,
                            into,
                        );
                    }
                }
                for stmt in &case.statements {
                    mark_captures_in_stmt(
                        stmt,
                        owner,
                        declared,
                        outer_locals,
                        &mut case_bound,
                        into,
                    );
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let mut try_bound = bound.clone();
            for resource in resources {
                mark_captures_in_stmt(
                    resource,
                    owner,
                    declared,
                    outer_locals,
                    &mut try_bound,
                    into,
                );
            }
            mark_captures_in_block(body, owner, declared, outer_locals, &mut try_bound, into);
            for catch in catches {
                let mut catch_bound = bound.clone();
                catch_bound.insert(catch.name.clone());
                mark_captures_in_block(
                    &catch.body,
                    owner,
                    declared,
                    outer_locals,
                    &mut catch_bound,
                    into,
                );
            }
            if let Some(finally_block) = finally_block {
                mark_captures_in_block(
                    finally_block,
                    owner,
                    declared,
                    outer_locals,
                    &mut bound.clone(),
                    into,
                );
            }
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                mark_captures_in_expr(arg, owner, declared, outer_locals, bound, into);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            mark_captures_in_block(
                block,
                owner,
                declared,
                outer_locals,
                &mut bound.clone(),
                into,
            );
        }
        Stmt::Return(None)
        | Stmt::LocalType(_)
        | Stmt::Break(_)
        | Stmt::Continue(_)
        | Stmt::Unsupported(_) => {}
    }
}

fn mark_captures_in_expr(
    expr: &Expr,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    outer_locals: &BTreeMap<String, JavaType>,
    bound: &BTreeSet<String>,
    into: &mut BTreeMap<String, TypeStorageFacts>,
) {
    match expr {
        Expr::Var(name, _) => mark_captured_local(name, owner, declared, outer_locals, bound, into),
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            mark_captures_in_expr(receiver, owner, declared, outer_locals, bound, into);
        }
        Expr::ArrayAccess(array, index) => {
            mark_captures_in_expr(array, owner, declared, outer_locals, bound, into);
            mark_captures_in_expr(index, owner, declared, outer_locals, bound, into);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions {
                mark_captures_in_expr(dimension, owner, declared, outer_locals, bound, into);
            }
            if let Some(initializer) = initializer {
                for item in initializer {
                    mark_captures_in_expr(item, owner, declared, outer_locals, bound, into);
                }
            }
        }
        Expr::ArrayInitializer(items) => {
            for item in items {
                mark_captures_in_expr(item, owner, declared, outer_locals, bound, into);
            }
        }
        Expr::Binary { left, right, .. } => {
            mark_captures_in_expr(left, owner, declared, outer_locals, bound, into);
            mark_captures_in_expr(right, owner, declared, outer_locals, bound, into);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            for child in [condition, then_expr, else_expr] {
                mark_captures_in_expr(child, owner, declared, outer_locals, bound, into);
            }
        }
        Expr::Switch { selector, cases } => {
            mark_captures_in_expr(selector, owner, declared, outer_locals, bound, into);
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(label) = label {
                        mark_captures_in_expr(label, owner, declared, outer_locals, bound, into);
                    }
                }
                mark_captures_in_expr(&case.value, owner, declared, outer_locals, bound, into);
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                mark_captures_in_expr(receiver, owner, declared, outer_locals, bound, into);
            }
            for arg in args {
                mark_captures_in_expr(arg, owner, declared, outer_locals, bound, into);
            }
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            if let Some(qualifier) = qualifier {
                mark_captures_in_expr(qualifier, owner, declared, outer_locals, bound, into);
            }
            for arg in args {
                mark_captures_in_expr(arg, owner, declared, outer_locals, bound, into);
            }
            if let Some(body) = body {
                mark_anonymous_capture_aliases(body, owner, declared, outer_locals, into);
            }
        }
        Expr::Lambda { params, body, ..} => {
            let mut lambda_bound = bound.clone();
            lambda_bound.extend(params.iter().map(|param| param.name.clone()));
            match body {
                LambdaBody::Expr(expr) => {
                    mark_captures_in_expr(expr, owner, declared, outer_locals, &lambda_bound, into)
                }
                LambdaBody::Block(block) => mark_captures_in_block(
                    block,
                    owner,
                    declared,
                    outer_locals,
                    &mut lambda_bound,
                    into,
                ),
            }
        }
        Expr::Literal(_)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

/// Existing references and assignment results may already be reachable from
/// another place. A fresh constructor alone does not establish sharing, but
/// `a[i] = new Node()` both stores and returns the reference to that object.
fn expr_reuses_handle(expr: &Expr, owner: &TypeDecl, locals: &BTreeMap<String, JavaType>) -> bool {
    matches!(expr, Expr::Var(_, _) | Expr::FieldAccess(..) | Expr::This)
        || (matches!(
            expr,
            Expr::Binary {
                op: crate::java_ir::BinaryOp::Assign,
                ..
            }
        ) && !matches!(
            assignment_result_java_type(expr, owner, locals),
            JavaType::Primitive(_) | JavaType::Void
        ))
}

fn assignment_result_java_type(
    expr: &Expr,
    owner: &TypeDecl,
    locals: &BTreeMap<String, JavaType>,
) -> JavaType {
    let mut env = crate::types::TypeEnv::new();
    for member in &owner.members {
        if let Member::Field(field) = member {
            env.insert_field(field.name.clone(), field.ty.clone());
        }
    }
    for (name, ty) in locals {
        env.insert_local(name.clone(), ty.clone());
    }
    crate::types::infer_expr_type(expr, &env)
}

/// The declared type a handle refers to, when that is cheap to see.
fn handle_type_name(
    expr: &Expr,
    owner: &TypeDecl,
    declared: &SourceStorageNames,
    locals: &BTreeMap<String, JavaType>,
) -> Option<String> {
    match expr {
        Expr::This => declared.contains(&owner.name).then(|| owner.name.clone()),
        Expr::Var(name, _) => locals
            .get(name)
            .and_then(|ty| declared_type_name(ty, &owner.name, declared)),
        Expr::FieldAccess(receiver, field, _) if matches!(receiver.as_ref(), Expr::This) => {
            field_type_name(owner, field, declared)
        }
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign,
            ..
        } => declared_type_name(
            &assignment_result_java_type(expr, owner, locals),
            &owner.name,
            declared,
        ),
        _ => None,
    }
}

fn local_types_from_params(params: &[crate::java_ir::Param]) -> BTreeMap<String, JavaType> {
    params
        .iter()
        .map(|param| (param.name.clone(), param.ty.clone()))
        .collect()
}

fn field_type_name(owner: &TypeDecl, field: &str, declared: &SourceStorageNames) -> Option<String> {
    owner.members.iter().find_map(|member| match member {
        Member::Field(decl) if decl.name == field => {
            declared_type_name(&decl.ty, &owner.name, declared)
        }
        _ => None,
    })
}

fn field_storage_type_names(
    owner: &TypeDecl,
    field: &str,
    declared: &SourceStorageNames,
) -> Vec<String> {
    owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Field(decl) if decl.name == field => {
                Some(declared_storage_type_names(&decl.ty, &owner.name, declared))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// Declared source types that are physically reachable through a stored value of
/// `ty`.
///
/// Static reachability is a `Send + Sync` question for the whole Rust static's
/// object graph, so `Cell[]` and `List<Cell>` both carry `Cell` even though most
/// other storage facts deliberately ask for the single nominal type a slot
/// names.
fn declared_storage_type_names(
    ty: &JavaType,
    owner_name: &str,
    declared: &SourceStorageNames,
) -> Vec<String> {
    let mut out = Vec::new();
    collect_declared_storage_type_names(ty, owner_name, declared, &mut out);
    out.sort();
    out.dedup();
    out
}

fn collect_declared_storage_type_names(
    ty: &JavaType,
    owner_name: &str,
    declared: &SourceStorageNames,
    into: &mut Vec<String>,
) {
    match ty {
        JavaType::Array(inner) | JavaType::Nullable(inner) => {
            collect_declared_storage_type_names(inner, owner_name, declared, into)
        }
        JavaType::Named { args, .. } => {
            if let Some(declared_name) = declared_type_name(ty, owner_name, declared) {
                into.push(declared_name);
            }
            for arg in args {
                collect_declared_storage_type_names(arg, owner_name, declared, into);
            }
        }
        JavaType::Wildcard(Some(WildcardBound::Extends(bound)))
        | JavaType::Wildcard(Some(WildcardBound::Super(bound))) => {
            collect_declared_storage_type_names(bound, owner_name, declared, into);
        }
        _ => {}
    }
}

/// The declared source type a Java type names, ignoring anything external.
fn declared_type_name(
    ty: &JavaType,
    owner_name: &str,
    declared: &SourceStorageNames,
) -> Option<String> {
    let JavaType::Named { name, .. } = ty else {
        return None;
    };
    if declared.contains(name) {
        return Some(name.clone());
    }
    if name.contains(['.', '$']) {
        return declared.qualified_source(name);
    }
    let simple = simple_name(name);
    let owner_package = package_name(owner_name);
    let same_package_matches = declared
        .iter()
        .filter(|declared_name| {
            simple_name(declared_name) == simple && package_name(declared_name) == owner_package
        })
        .collect::<Vec<_>>();
    if same_package_matches.len() == 1 {
        return Some((*same_package_matches[0]).clone());
    }
    let simple_matches = declared
        .iter()
        .filter(|declared_name| simple_name(declared_name) == simple)
        .collect::<Vec<_>>();
    (simple_matches.len() == 1).then(|| (*simple_matches[0]).clone())
}

fn declared_type_name_from_name(name: &str, declared: &SourceStorageNames) -> Option<String> {
    if declared.contains(name) {
        return Some(name.to_string());
    }
    if name.contains(['.', '$']) {
        return declared.qualified_source(name);
    }
    let simple = simple_name(name);
    let simple_matches = declared
        .iter()
        .filter(|declared_name| simple_name(declared_name) == simple)
        .collect::<Vec<_>>();
    (simple_matches.len() == 1).then(|| (*simple_matches[0]).clone())
}

fn simple_name(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn package_name(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(package, _)| package)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Span;
    use crate::java_ir::FieldDecl;

    #[test]
    fn the_order_is_monotone_and_join_is_max() {
        assert!(StorageStrategy::Value < StorageStrategy::SharedImmutable);
        assert!(StorageStrategy::SharedImmutable < StorageStrategy::SharedLocal);
        assert!(StorageStrategy::SharedLocal < StorageStrategy::SharedSync);
        assert_eq!(
            StorageStrategy::Value.join(StorageStrategy::SharedLocal),
            StorageStrategy::SharedLocal
        );
        assert_eq!(
            StorageStrategy::SharedSync.join(StorageStrategy::Value),
            StorageStrategy::SharedSync
        );
    }

    #[test]
    fn the_decision_rule_matches_the_design_table() {
        let value = TypeStorageFacts::default();
        assert_eq!(value.strategy(), StorageStrategy::Value);

        let aliased_immutable = TypeStorageFacts {
            locally_aliased: true,
            ..Default::default()
        };
        assert_eq!(
            aliased_immutable.strategy(),
            StorageStrategy::SharedImmutable
        );

        let aliased_mutable = TypeStorageFacts {
            locally_aliased: true,
            mutated: true,
            ..Default::default()
        };
        assert_eq!(aliased_mutable.strategy(), StorageStrategy::SharedLocal);

        let threaded = TypeStorageFacts {
            locally_aliased: true,
            mutated: true,
            threaded: true,
            ..Default::default()
        };
        assert_eq!(threaded.strategy(), StorageStrategy::SharedSync);
    }

    #[test]
    fn unique_nested_emitted_name_resolves_simple_storage_alias() {
        let mut plan = StoragePlan::default();
        plan.insert(
            "CSVFormat_Builder".to_string(),
            TypeStorageFacts {
                locally_aliased: true,
                mutated: true,
                ..Default::default()
            },
        );

        assert_eq!(plan.strategy("Builder"), StorageStrategy::SharedLocal);
        assert!(plan.placement("Builder").interior_mutable());

        plan.insert(
            "Other_Builder".to_string(),
            TypeStorageFacts {
                locally_aliased: true,
                mutated: true,
                ..Default::default()
            },
        );
        assert_eq!(
            plan.strategy("Builder"),
            StorageStrategy::Value,
            "ambiguous simple nested aliases must not guess"
        );
    }

    /// `Returned` alone is not sharing: the value moves out, it does not become
    /// reachable from two places. `Stored` is.
    #[test]
    fn returned_alone_stays_value_but_stored_does_not() {
        let returned = TypeStorageFacts {
            escape: Escape::Returned,
            ..Default::default()
        };
        assert_eq!(returned.strategy(), StorageStrategy::Value);

        let stored = TypeStorageFacts {
            escape: Escape::Stored,
            ..Default::default()
        };
        assert_eq!(stored.strategy(), StorageStrategy::SharedImmutable);
    }

    /// An unmodelled boundary could retain the reference, so it must land on
    /// the shared side: a wrong answer there is silent, over-sharing is not.
    #[test]
    fn an_unknown_boundary_is_shared() {
        let unknown = TypeStorageFacts {
            escape: Escape::UnknownBoundary,
            mutated: true,
            ..Default::default()
        };
        assert_eq!(unknown.strategy(), StorageStrategy::SharedLocal);
    }

    #[test]
    fn non_forwardable_shared_surface_is_not_shared_immutable() {
        let facts = TypeStorageFacts {
            escape: Escape::Stored,
            surface_forwardable: false,
            ..Default::default()
        };

        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
        assert_eq!(facts.placement(), StoragePlacement::new(true, true, false));
        assert!(facts.placement().is_implemented());
    }

    #[test]
    fn mutated_static_reachable_shared_type_reports_sync_strategy() {
        let facts = TypeStorageFacts {
            escape: Escape::Stored,
            mutated: true,
            static_reachable: true,
            ..Default::default()
        };

        assert_eq!(facts.strategy(), StorageStrategy::SharedSync);
        assert_eq!(facts.handle(), SharedHandle::Sync);
        assert_eq!(facts.placement(), StoragePlacement::new(true, true, true));
    }

    #[test]
    fn storage_plan_merge_preserves_conservative_evidence() {
        let mut base = StoragePlan::default();
        base.insert(
            "Node".to_string(),
            TypeStorageFacts {
                escape: Escape::Stored,
                locally_aliased: true,
                ..Default::default()
            },
        );
        let mut extra = StoragePlan::default();
        extra.insert(
            "Node".to_string(),
            TypeStorageFacts {
                mutated: true,
                mutation_provably_absent: false,
                static_reachable: true,
                ..Default::default()
            },
        );
        extra.insert(
            "Leaf".to_string(),
            TypeStorageFacts {
                escape: Escape::UnknownBoundary,
                ..Default::default()
            },
        );

        base.extend_from(extra);

        let node = base.facts("Node").expect("merged Node facts");
        assert_eq!(node.escape, Escape::Stored);
        assert!(node.locally_aliased);
        assert!(node.mutated);
        assert!(!node.mutation_provably_absent);
        assert!(node.static_reachable);
        assert_eq!(node.strategy(), StorageStrategy::SharedSync);
        assert_eq!(node.handle(), SharedHandle::Sync);
        assert_eq!(base.strategy("Leaf"), StorageStrategy::SharedImmutable);
    }

    #[test]
    fn storage_strategy_simple_owner_uses_same_package_before_first_simple_match() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_class("a.Item"),
                empty_class("b.Item"),
                TypeDecl {
                    source_names: None,
                    original_declaration: None,
            compiler_anonymous_origin: None,
                    kind: TypeKind::Class,
                    name: "b.Holder".to_string(),
                    type_params: Vec::new(),
                    type_param_bounds: Vec::new(),
                    modifiers: Vec::new(),
                    extends: None,
                    implements: Vec::new(),
                    permits: Vec::new(),
                    members: vec![Member::Field(FieldDecl {
            original_type_use: None,
                        name: "held".to_string(),
                        ty: JavaType::Named {
                            name: "Item".to_string(),
                            args: Vec::new(),
                        },
                        modifiers: vec![Modifier::Static],
                        initializer: None,
                        span: Span::default(),
                    })],
                    static_init_blocks: Vec::new(),
                    span: Span::default(),
                },
            ],
        };

        let plan = plan_storage_strategies(&program, &UsageFacts::default());

        assert!(
            !plan
                .facts("a.Item")
                .expect("a.Item storage facts")
                .static_reachable
        );
        assert!(
            plan.facts("b.Item")
                .expect("b.Item storage facts")
                .static_reachable
        );
    }

    #[test]
    fn source_subtype_reachability_prefers_same_package_super_edge() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                empty_class("a.Base"),
                empty_class("b.Base"),
                TypeDecl {
                    source_names: None,
                    original_declaration: None,
            compiler_anonymous_origin: None,
                    kind: TypeKind::Class,
                    name: "b.Child".to_string(),
                    type_params: Vec::new(),
                    type_param_bounds: Vec::new(),
                    modifiers: Vec::new(),
                    extends: Some("Base".to_string()),
                    implements: Vec::new(),
                    permits: Vec::new(),
                    members: Vec::new(),
                    static_init_blocks: Vec::new(),
                    span: Span::default(),
                },
            ],
        };

        assert!(source_subtype_reaches(&program, "b.Child", "b.Base", &SourceStorageNames::new(&program)));
        assert!(
            !source_subtype_reaches(&program, "b.Child", "a.Base", &SourceStorageNames::new(&program)),
            "bare super edge must not reach the first same-simple package peer"
        );
    }

    fn empty_class(name: &str) -> TypeDecl {
        TypeDecl {
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: None,
            kind: TypeKind::Class,
            name: name.to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members: Vec::new(),
            static_init_blocks: Vec::new(),
            span: Span::default(),
        }
    }
}

#[cfg(test)]
mod constructor_mutation_tests {
    use super::*;
    use crate::parser::parse_java_source;

    #[test]
    fn implicit_object_equals_in_own_and_inherited_bodies_requires_identity_storage() {
        let source = r#"
class Direct { boolean same(Object other) { return this.equals(other); } }
interface I { default boolean same(Object other) { return this.equals(other); } }
class Inherited implements I {}
class Unused {}
class Overload { boolean equals(String other) { return true; } boolean same(String other) { return this.equals(other); } }
"#;
        for name in ["Direct", "Inherited"] {
            let facts = facts_of(source, name);
            assert!(facts.borrowed_object_dispatch, "{name}");
            assert!(!facts.locally_aliased, "{name}");
            assert_eq!(
                strategy_of(source, name),
                StorageStrategy::SharedImmutable,
                "{name}"
            );
        }
        for name in ["Unused", "Overload"] {
            assert!(!facts_of(source, name).borrowed_object_dispatch, "{name}");
            assert_eq!(strategy_of(source, name), StorageStrategy::Value, "{name}");
        }
    }

    #[test]
    fn mutating_object_protocol_requires_a_handle_without_inventing_local_aliases() {
        let source = r#"
class Mutable { int calls; public String toString() { calls++; return "x"; } }
class Child extends Mutable {}
class ReadOnly { public String toString() { return "x"; } }
class HashMutable { int calls; public int hashCode() { calls++; return 1; } }
class HashChild extends HashMutable {}
class HashReadOnly { public int hashCode() { return 1; } }
class EqualsMutable { int calls; public boolean equals(Object other) { calls++; return true; } }
class EqualsChild extends EqualsMutable {}
class EqualsReadOnly { public boolean equals(Object other) { return true; } }
class EqualsOverload { int calls; public boolean equals(String other) { calls++; return true; } }
class EqualsStatic { static int calls; public static boolean equals(Object other) { calls++; return true; } }
class EqualsGeneric<Object> { int calls; public boolean equals(Object other) { calls++; return true; } }
"#;
        assert_eq!(strategy_of(source, "Mutable"), StorageStrategy::SharedLocal);
        assert_eq!(strategy_of(source, "Child"), StorageStrategy::SharedLocal);
        assert_eq!(strategy_of(source, "ReadOnly"), StorageStrategy::Value);
        assert_eq!(
            strategy_of(source, "HashMutable"),
            StorageStrategy::SharedLocal
        );
        assert_eq!(
            strategy_of(source, "HashChild"),
            StorageStrategy::SharedLocal
        );
        assert_eq!(strategy_of(source, "HashReadOnly"), StorageStrategy::Value);
        let facts = facts_of(source, "Mutable");
        assert!(facts.borrowed_object_dispatch);
        assert!(!facts.locally_aliased);
        for name in ["EqualsMutable", "EqualsChild"] {
            assert_eq!(
                strategy_of(source, name),
                StorageStrategy::SharedLocal,
                "{name}"
            );
            let facts = facts_of(source, name);
            assert!(facts.borrowed_object_dispatch, "{name}");
            assert!(!facts.locally_aliased, "{name}");
        }
        for name in [
            "EqualsReadOnly",
            "EqualsOverload",
            "EqualsStatic",
            "EqualsGeneric",
        ] {
            assert_eq!(strategy_of(source, name), StorageStrategy::Value, "{name}");
            assert!(!facts_of(source, name).borrowed_object_dispatch, "{name}");
        }
    }

    #[test]
    fn erased_local_alias_retains_the_concrete_source_identity() {
        let source = "class Value {} class Use { void retain(Value original) { Object erased = original; } }";
        assert_eq!(
            strategy_of(source, "Value"),
            StorageStrategy::SharedImmutable
        );
    }

    #[test]
    fn fresh_erased_allocations_require_dispatch_handles_not_fake_aliases() {
        for declaration in [
            "void run() { Object value = new Payload(); }",
            "void run() { Object value = null; value = new Payload(); }",
            "Object value = new Payload();",
            "Object make() { return new Payload(); }",
            "void run(boolean choice) { Object value = choice ? new Payload() : new Payload(); }",
            "void run() { Object value = (Object) new Payload(); }",
            "static void accept(Object value) {} void run() { accept(new Payload()); }",
            "static class Holder { Holder(Object value) {} } void run() { new Holder(new Payload()); }",
            "Payload concrete() { return new Payload(); } Object erased() { return concrete(); }",
        ] {
            let source = format!("class Payload {{}} class Use {{ {declaration} }}");
            let storage = facts_of(&source, "Payload");
            assert!(
                storage.borrowed_object_dispatch,
                "{declaration}: {storage:?}"
            );
            assert_eq!(
                storage.strategy(),
                StorageStrategy::SharedImmutable,
                "{declaration}"
            );
            assert!(
                !storage.locally_aliased(),
                "fresh allocation is retained, not a fabricated local alias: {declaration}"
            );
        }
        assert_eq!(
            strategy_of(
                "class Payload {} class Use { Payload make() { return new Payload(); } }",
                "Payload"
            ),
            StorageStrategy::Value,
        );
    }

    /// Resolves first, because nested type names are qualified during
    /// resolution and the plan is keyed by the qualified name — the same
    /// program the lowering pipeline hands it.
    fn strategy_of(source: &str, type_name: &str) -> StorageStrategy {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        plan_storage_strategies(&resolved.program, &usage).strategy(type_name)
    }

    fn facts_of(source: &str, type_name: &str) -> TypeStorageFacts {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        plan_storage_strategies(&resolved.program, &usage)
            .facts(type_name)
            .unwrap_or_else(|| panic!("missing storage facts for {type_name}"))
            .clone()
    }

    #[test]
    fn native_callback_capture_domains_are_scoped_to_the_callable_origin() {
        let parsed = parse_java_source(
            r#"
            import java.util.function.DoubleUnaryOperator;
            import java.util.function.IntUnaryOperator;
            class CaptureDomains {
                static final DoubleUnaryOperator GLOBAL = global();
                static DoubleUnaryOperator global() {
                    double[] values = new double[]{1};
                    return x -> { values[0] += x; return values[0]; };
                }
                static IntUnaryOperator local() {
                    int[] values = new int[]{1};
                    return x -> values[0] + x;
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);
        let owner = |name: &str| {
            resolved.facts.captures.owners.iter().find(|owner|
            matches!(&owner.origin, crate::facts::CaptureOrigin::Method { method_name, .. } if method_name == name)
        ).unwrap()
        };
        let global = owner("global");
        let local = owner("local");
        let binding =
            |owner: &crate::facts::CaptureOwner| owner.captures[0].binding.clone().unwrap();
        assert_eq!(
            binding(global),
            binding(local),
            "this regression requires colliding callable-local IDs"
        );
        assert!(plan.native_capture_requires_sync(&global.origin, &binding(global)));
        assert!(!plan.native_capture_requires_sync(&local.origin, &binding(local)));
        assert!(global.target_type.is_some() && local.target_type.is_some());
    }

    #[test]
    fn named_native_callbacks_propagate_sync_through_inherited_payload_fields() {
        let parsed = parse_java_source(include_str!(
            "../tests/corpus/numbers/NamedGlobalSamProbe.java"
        ));
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage_with_facts(&resolved.program, &resolved.facts);
        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);
        for name in [
            "NamedGlobalSamProbe.Operation",
            "NamedGlobalSamProbe.Base",
            "NamedGlobalSamProbe.Payload",
        ] {
            assert!(
                plan.placement(name).sync(),
                "{name} must be reachable through the native callback"
            );
        }
    }

    #[test]
    fn chained_reference_assignment_results_require_canonical_mutable_storage() {
        assert_eq!(
            strategy_of(
                include_str!("../tests/fixtures/chained_reference_assignments.java"),
                "AssignmentNode"
            ),
            StorageStrategy::SharedLocal,
        );
        let source = "class StoredNode { int value; } class Owner { static void fill(StoredNode[] cells) { cells[0] = cells[1] = new StoredNode(); } static void update(StoredNode value) { value.value = 7; } }";
        assert_eq!(
            strategy_of(source, "StoredNode"),
            StorageStrategy::SharedLocal
        );
        assert_eq!(strategy_of(source, "Owner"), StorageStrategy::Value);
        let primitive = "class Owner { static int fill() { int[] cells = new int[2]; int value = (cells[0] = cells[1] = 7); return value; } }";
        assert_eq!(strategy_of(primitive, "Owner"), StorageStrategy::Value);
    }

    #[test]
    fn returning_existing_receiver_retains_observable_identity() {
        assert_eq!(
            strategy_of(
                "class Fluent { int value; Fluent same() { return this; } void update() { value++; } }",
                "Fluent",
            ),
            StorageStrategy::SharedLocal,
        );
    }

    #[test]
    fn returning_fresh_constructor_result_does_not_invent_an_alias() {
        assert_eq!(
            strategy_of(
                "class Fresh { int value; static Fresh make() { return new Fresh(); } void update() { value++; } }",
                "Fresh",
            ),
            StorageStrategy::Value,
        );
    }

    #[test]
    fn declared_non_static_inner_requires_shared_mutable_outer_storage() {
        let parsed = parse_java_source(
            r#"
class Outer {
    int value;
    class Inner { int get() { return value; } }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);

        assert_eq!(plan.strategy("Outer"), StorageStrategy::SharedLocal);
    }

    #[test]
    fn source_null_assertion_helper_does_not_make_argument_escape() {
        let facts = facts_of(
            r#"
class NullCheckHelper {
    static Object checkNotNull(Object value) {
        if (value == null) throw new RuntimeException();
        return value;
    }
}
class CopyTarget {
    int count;
    static void copy(CopyTarget source, CopyTarget dest) {
        NullCheckHelper.checkNotNull(source);
        NullCheckHelper.checkNotNull(dest);
        dest.count = source.count;
    }
}
"#,
            "CopyTarget",
        );
        assert_eq!(facts.escape(), Escape::LocalOnly, "{facts:?}");
        assert!(!facts.locally_aliased(), "{facts:?}");
    }

    /// A constructor writing its own fields is **not** mutation in this
    /// lattice.
    ///
    /// `mutated` decides `SharedImmutable` (`Rc<T>`) against `SharedLocal`
    /// (`Rc<RefCell<T>>`, borrow discipline, panic risk), and the question it
    /// asks is whether a value is mutated *after being shared*. Construction
    /// necessarily precedes any alias, so counting it put the exact population
    /// the design expects in `SharedImmutable` — value objects and keys — into
    /// the harder tier.
    #[test]
    fn constructor_field_writes_do_not_make_a_type_mutable() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Key {
        final int v;
        Key(int v) { this.v = v; }
        int get() { return v; }
    }
    static int run() { Key a = new Key(1); Key b = a; return b.get(); }
}
"#,
            "Outer.Key",
        );
        assert_eq!(strategy, StorageStrategy::SharedImmutable);
    }

    /// The negative: a write from an ordinary method still counts, or the
    /// distinction would be meaningless.
    #[test]
    fn a_method_field_write_still_makes_a_type_mutable() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Cell {
        int v;
        Cell(int v) { this.v = v; }
        void set(int x) { this.v = x; }
        int get() { return v; }
    }
    static int run() { Cell a = new Cell(1); Cell b = a; a.set(2); return b.get(); }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn aggregate_field_mutation_in_a_shared_subtype_requires_interior_mutability() {
        let strategy = strategy_of(
            r#"
import java.util.ArrayList;
import java.util.List;

class AggregateBase<T> {}
class AggregateChild<T> extends AggregateBase<T> {
    double[] values = new double[2];
    List<T> items = new ArrayList<T>();

    void setValue(int index, double value) { values[index] = value; }
    void setItem(int index, T value) { items.set(index, value); }
}
class AggregateUse {
    static AggregateBase<String> mutate(AggregateChild<String> value) {
        AggregateChild<String> alias = value;
        value.setValue(0, 1.0);
        return alias;
    }
}
"#,
            "AggregateChild",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn aliased_interface_field_forwarders_do_not_claim_immutable_storage() {
        let source = r#"
interface Stream { int next(); }
class Counter implements Stream { int n; public int next() { return n++; } }
class Forwarder {
    Stream source;
    Forwarder(Stream value) { source = value; }
    int read() { return Helpers.read(source); }
}
class Child extends Forwarder { Child(Stream value) { super(value); } }
class Helpers {
    static int read(Stream source) { return source.next(); }
    static Forwarder alias(Forwarder owner) { Forwarder copy = owner; return copy; }
    static Child aliasChild(Child owner) { Child copy = owner; return copy; }
}
"#;
        assert_eq!(
            strategy_of(source, "Forwarder"),
            StorageStrategy::SharedLocal
        );
        assert_eq!(strategy_of(source, "Child"), StorageStrategy::SharedLocal);
    }

    #[test]
    fn inherited_aggregate_mutators_make_a_shared_subtype_interior_mutable() {
        let strategy = strategy_of(
            r#"
import java.util.ArrayList;
import java.util.List;

class MutableAggregateBase<T> {
    double[] values = new double[2];
    List<T> items = new ArrayList<T>();

    void setValue(int index, double value) { values[index] = value; }
    void setItem(int index, T value) { items.set(index, value); }
}
class MutableAggregateChild<T> extends MutableAggregateBase<T> {}
class MutableAggregateUse {
    static MutableAggregateBase<String> alias(MutableAggregateChild<String> value) {
        MutableAggregateChild<String> copy = value;
        return copy;
    }
}
"#,
            "MutableAggregateChild",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn constructor_write_through_parameter_still_makes_that_type_mutable() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Cell {
        int v;
    }
    static final class MutatesOther {
        MutatesOther(Cell cell) { cell.v = 2; }
    }
    static int run(Cell a) {
        Cell b = a;
        new MutatesOther(a);
        return b.v;
    }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn records_participate_in_the_storage_lattice() {
        let strategy = strategy_of(
            r#"
record Cell(int v) {}

class Outer {
    static int run(Cell a) {
        Cell b = a;
        return b.v();
    }
}
"#,
            "Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedImmutable);
    }

    #[test]
    fn erased_object_cast_to_source_supertype_shares_recovered_hierarchy_family() {
        let source = r#"
class Use {
    static boolean run(Object value) {
        A first = (A) value;
        A second = (A) value;
        return first == second;
    }
}
class A {
    int v;
}
class B extends A {
}
"#;
        assert_eq!(strategy_of(source, "A"), StorageStrategy::SharedImmutable);
        assert_eq!(strategy_of(source, "B"), StorageStrategy::SharedImmutable);
    }

    #[test]
    fn for_initializer_locals_feed_alias_and_mutation_facts() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Cell {
        int v;
    }
    static int run(Cell a) {
        for (Cell b = a; b.v < 10; ) {
            b.v = 2;
            break;
        }
        return a.v;
    }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn enhanced_for_source_element_keeps_array_and_loop_alias_shared() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Cell { int value; }
    static int run() {
        Cell[] values = {new Cell()};
        for (Cell value : values) { value.value = 9; }
        return values[0].value;
    }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedLocal);
    }

    #[test]
    fn static_reachability_propagates_through_instance_fields() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static Holder ROOT;
    static final class Holder {
        Cell cell;
    }
    static final class Cell {
        int v;
        void set(int x) { this.v = x; }
    }
    static int run(Cell a) { Cell b = a; a.set(1); return b.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn statically_reachable_interface_container_needs_sync_cell() {
        let strategy = strategy_of(
            r#"
interface Counter { int read(); }
class Holder {
    Counter counter = new Counter() {
        int value = 1;
        public int read() { return value; }
    };
}
class Root { static Holder holder = new Holder(); }
"#,
            "Holder",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn named_implementor_allocated_into_static_interface_field_is_sync() {
        let source = r#"
interface Worker { int read(); }
class NamedWorker implements Worker {
    public int read() { return 7; }
}
class Root {
    static Worker worker = new NamedWorker();
}
"#;
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let reachable = statically_reachable_source_type_names(&resolved.program);
        assert!(reachable.contains("NamedWorker"), "{reachable:?}");
        let usage = crate::usage::analyze_usage(&resolved.program);
        let plan = plan_storage_strategies(&resolved.program, &usage);
        assert_eq!(
            plan.strategy("NamedWorker"),
            StorageStrategy::SharedImmutable
        );
        assert!(plan.placement("NamedWorker").sync());
    }

    #[test]
    fn named_implementor_allocated_in_static_block_is_sync() {
        let source = r#"
import java.util.Map;
import java.util.HashMap;
interface Worker { int read(); }
class NamedWorker implements Worker {
    public int read() { return 7; }
}
class Root {
    static Map<String, Worker> workers;
    static {
        Map<String, Worker> local = new HashMap<>();
        local.put("worker", new NamedWorker());
        workers = local;
    }
}
"#;
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let reachable = statically_reachable_source_type_names(&resolved.program);
        assert!(reachable.contains("NamedWorker"), "{reachable:?}");
        let usage = crate::usage::analyze_usage(&resolved.program);
        let plan = plan_storage_strategies(&resolved.program, &usage);
        assert_eq!(
            plan.strategy("NamedWorker"),
            StorageStrategy::SharedImmutable
        );
        assert!(plan.placement("NamedWorker").sync());
    }

    #[test]
    fn statically_reachable_subclass_inherits_interface_cell_requirement() {
        let strategy = strategy_of(
            r#"
interface Counter { int read(); }
class Base {
    Counter counter = new Counter() {
        int value = 1;
        public int read() { return value; }
    };
}
class Child extends Base {}
class Root { static Child holder = new Child(); }
"#,
            "Child",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn static_reachability_sees_array_element_types() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static Cell[] CELLS;
    static final class Cell {
        int v;
        void set(int x) { this.v = x; }
    }
    static int run(Cell a) { Cell b = a; a.set(1); return b.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn static_reachability_propagates_through_array_fields() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static Holder ROOT;
    static final class Holder {
        Cell[] cells;
    }
    static final class Cell {
        int v;
        void set(int x) { this.v = x; }
    }
    static int run(Cell a) { Cell b = a; a.set(1); return b.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn field_storage_sees_array_element_types() {
        let strategy = strategy_of(
            r#"
public class Outer {
    Cell[] cells;
    static final class Cell {
        int v;
    }
    static int run(Cell a) { return a.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedImmutable);
    }

    #[test]
    fn field_storage_sees_generic_argument_types() {
        let strategy = strategy_of(
            r#"
import java.util.List;

public class Outer {
    List<Cell> cells;
    static final class Cell {
        int v;
    }
    static int run(Cell a) { return a.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedImmutable);
    }

    #[test]
    fn constructed_inner_class_outer_capture_forces_mutable_shared_outer_plan() {
        let parsed = parse_java_source(
            r#"
public class Outer {
    int base = 10;
    class Inner {
        int get() { return base; }
    }
    int run() {
        Inner inner = new Inner();
        base = 20;
        return inner.get();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);

        assert_eq!(
            plan_storage_strategies(&resolved.program, &usage).strategy("Outer"),
            StorageStrategy::Value,
            "usage alone cannot see the outer-this handle required by constructed inner classes"
        );

        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);
        let facts = plan.facts("Outer").expect("Outer storage facts");
        assert_eq!(facts.escape, Escape::Stored);
        assert!(facts.mutated);
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
        assert!(facts.placement().is_implemented());
    }

    #[test]
    fn constructor_calling_inner_factory_requires_stable_self_handle() {
        let parsed = parse_java_source(
            r#"
class Outer {
    class Inner {}

    Outer() {
        initialize();
    }

    void initialize() {
        new Inner();
    }
}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);
        let facts = plan.facts("Outer").expect("Outer storage facts");

        assert!(facts.constructor_self_escapes());
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
    }

    #[test]
    fn anonymous_object_capture_marks_mutated_factory_argument_shared_local() {
        let facts = facts_of(
            r#"
interface Reader { int read(); }
class Node { int value; Node(int value) { this.value = value; } }
class CapturedMutableAnonymousReader {
    static Reader make(Node node) {
        return new Reader() { public int read() { return node.value; } };
    }

    static int run() {
        Node node = new Node(3);
        Reader reader = make(node);
        node.value = 8;
        return reader.read();
    }
}
"#,
            "Node",
        );
        assert!(
            facts.locally_aliased(),
            "anonymous capture must retain the factory argument: {facts:?}"
        );
        assert!(
            facts.mutated(),
            "the caller mutates the captured node: {facts:?}"
        );
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
    }

    #[test]
    fn captured_interface_shares_implementors_not_the_abstract_payload() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.function.IntSupplier;
interface Reader { int read(); }
class Counter implements Reader { int value; public int read() { return value++; } }
class Factory { static IntSupplier capture(Reader reader) { return reader::read; } }
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        let plan = plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts);
        assert!(plan.facts("Reader").is_none());
        assert!(plan.facts("Counter").unwrap().locally_aliased());
    }

    #[test]
    fn anonymous_object_field_initializer_marks_factory_argument_stored() {
        let facts = facts_of(
            r#"
interface Reader { int read(); }
class Node { int value; Node(int value) { this.value = value; } }
class FieldInitializedAnonymousReader {
    static Reader make(Node node) {
        return new Reader() {
            Node retained = node;
            public int read() { return this.retained.value; }
        };
    }
    static int run() {
        Node node = new Node(3);
        Reader reader = make(node);
        node.value = 8;
        return reader.read();
    }
}
"#,
            "Node",
        );
        assert_eq!(facts.escape(), Escape::Stored, "{facts:?}");
        assert!(facts.mutated(), "{facts:?}");
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
    }

    #[test]
    fn nested_anonymous_field_member_write_marks_retained_type_mutable() {
        let facts = facts_of(
            r#"
interface Reader { int write(boolean enabled, int value); }
class Node { int value; Node(int value) { this.value = value; } }
class NestedAnonymousFieldWrite {
    static Reader make(Node node) {
        return new Reader() {
            Node retained = node;
            public int write(boolean enabled, int value) {
                if (enabled) { this.retained.value = value; }
                return this.retained.value;
            }
        };
    }
}
"#,
            "Node",
        );
        assert_eq!(facts.escape(), Escape::Stored, "{facts:?}");
        assert!(facts.mutated(), "{facts:?}");
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
    }

    #[test]
    fn anonymous_method_parameter_shadowing_is_not_an_outer_capture() {
        let facts = facts_of(
            r#"
interface Reader { int read(Node node); }
class Node { int value; Node(int value) { this.value = value; } }
class ShadowedAnonymousReader {
    static Reader make(Node node) {
        return new Reader() {
            public int read(Node node) { return node.value; }
        };
    }
}
"#,
            "Node",
        );
        assert!(
            !facts.locally_aliased(),
            "the anonymous method parameter shadows the factory parameter: {facts:?}"
        );
        assert_eq!(facts.strategy(), StorageStrategy::Value);
    }

    #[test]
    fn all_storage_placements_are_lowerable() {
        assert!(StoragePlacement::new(false, false, false).is_implemented());
        assert!(StoragePlacement::new(true, false, false).is_implemented());
        assert!(StoragePlacement::new(true, false, true).is_implemented());
        assert!(
            StoragePlacement::new(true, true, false).is_implemented(),
            "SharedLocal Rc<RefCell<T>> lowering is enabled for direct field borrows"
        );
        assert!(
            StoragePlacement::new(true, true, true).is_implemented(),
            "SharedSync Arc<Mutex<T>> lowering uses short-lived lock projections"
        );
    }

    #[test]
    fn field_storage_sees_wildcard_generic_bound_types() {
        let strategy = strategy_of(
            r#"
import java.util.List;

public class Outer {
    List<? extends Cell> cells;
    static final class Cell {
        int v;
    }
    static int run(Cell a) { return a.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedImmutable);
    }

    #[test]
    fn static_reachability_sees_wildcard_generic_bound_types() {
        let strategy = strategy_of(
            r#"
import java.util.List;

public class Outer {
    static List<? super Cell> CELLS;
    static final class Cell {
        int v;
        void set(int x) { this.v = x; }
    }
    static int run(Cell a) { Cell b = a; a.set(1); return b.v; }
}
"#,
            "Outer.Cell",
        );
        assert_eq!(strategy, StorageStrategy::SharedSync);
    }

    #[test]
    fn unknown_boundary_sees_field_argument_type() {
        let facts = facts_of(
            r#"
public class Outer {
    ExternalName cached;
    void send(Helper helper) { helper.consume(cached); }
}

class ExternalName {}
"#,
            "ExternalName",
        );
        assert_eq!(facts.escape, Escape::UnknownBoundary);
    }

    #[test]
    fn constructor_passing_this_to_unknown_boundary_plans_shared_sync_storage() {
        let facts = facts_of(
            r#"
class Worker implements Runnable {
    Thread thread;
    int value;
    Worker() { thread = new Thread(this); }
    public void run() { value++; }
}
"#,
            "Worker",
        );

        assert_eq!(facts.escape, Escape::UnknownBoundary);
        assert!(facts.threaded);
        assert!(facts.mutated);
        assert!(facts.constructor_self_escapes());
        assert_eq!(facts.strategy(), StorageStrategy::SharedSync);
        assert_eq!(facts.placement(), StoragePlacement::new(true, true, true));
    }

    #[test]
    fn inherited_constructor_passing_this_after_super_preserves_escape_fact() {
        let facts = facts_of(
            r#"
class Parser {
    Parser(Object parser) {}
}
class Worker extends Parser implements Runnable {
    Thread thread;
    int value;
    Worker(Object parser) {
        super(parser);
        thread = new Thread(this);
        thread.start();
    }
    public void run() { value++; }
}
"#,
            "Worker",
        );

        assert_eq!(facts.escape, Escape::UnknownBoundary);
        assert!(facts.threaded);
        assert!(facts.mutated);
        assert!(facts.constructor_self_escapes());
        assert_eq!(facts.strategy(), StorageStrategy::SharedSync);
    }

    #[test]
    fn unknown_boundary_sees_generic_field_argument_types() {
        let facts = facts_of(
            r#"
import java.util.List;

public class Outer {
    List<Cell> cached;
    void send(Helper helper) { helper.consume(cached); }
}

class Cell {}
"#,
            "Cell",
        );
        assert_eq!(facts.escape, Escape::UnknownBoundary);
    }

    /// A type that is never aliased stays `Value` whichever way it is written —
    /// the escape/alias inputs still gate everything.
    #[test]
    fn an_unaliased_type_stays_held_by_value() {
        let strategy = strategy_of(
            r#"
public class Outer {
    static final class Local {
        int v;
        Local(int v) { this.v = v; }
        int get() { return v; }
    }
    static int run() { Local a = new Local(1); return a.get(); }
}
"#,
            "Outer.Local",
        );
        assert_eq!(strategy, StorageStrategy::Value);
    }
}

#[cfg(test)]
mod handle_forwardable_surface_tests {
    use super::*;
    use crate::parser::parse_java_source;

    fn forwardable(source: &str, type_name: &str) -> bool {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        type_interface_surface_is_handle_forwardable(type_name, &resolved.program, &usage)
    }

    /// A `&self`-only interface forwards, so the tier is available.
    #[test]
    fn read_only_interface_surface_forwards() {
        assert!(forwardable(
            r#"
interface Named { String id(); }
class Fixed implements Named {
    private final String n;
    Fixed(String n) { this.n = n; }
    public String id() { return n; }
}
"#,
            "Fixed",
        ));
    }

    /// A mutating sibling makes the trait method `&mut self`, which now forwards
    /// through the cell-backed shared handle rather than blocking sharing.
    #[test]
    fn a_mutating_sibling_implementor_allows_cell_handle_forwarding() {
        let source = r#"
interface Shape { int size(); void grow(); }
class Fixed implements Shape {
    private final int s;
    Fixed(int s) { this.s = s; }
    public int size() { return s; }
    public void grow() { }
}
class Growing implements Shape {
    private int s;
    public int size() { return s; }
    public void grow() { s = s + 1; }
}
"#;
        assert!(forwardable(source, "Fixed"));
        assert!(forwardable(source, "Growing"));
    }

    #[test]
    fn camel_case_mutating_interface_method_forwards() {
        let source = r#"
interface Shape { void resetSize(); }
class Fixed implements Shape {
    private int s;
    public void resetSize() { s = 0; }
}
"#;
        assert!(forwardable(source, "Fixed"));
    }

    /// A type implementing nothing of ours has no surface to forward through.
    #[test]
    fn a_type_with_no_source_interface_forwards() {
        assert!(forwardable(
            r#"
class Plain {
    private int v;
    int get() { return v; }
}
"#,
            "Plain",
        ));
    }
}

#[cfg(test)]
mod placement_law_tests {
    use super::*;

    fn all_placements() -> Vec<StoragePlacement> {
        let mut out = Vec::new();
        for shared in [false, true] {
            for interior_mutable in [false, true] {
                for sync in [false, true] {
                    out.push(StoragePlacement::new(shared, interior_mutable, sync));
                }
            }
        }
        out
    }

    /// `join` is the lattice's least upper bound, so it must be commutative,
    /// associative, idempotent and extensive.
    ///
    /// These four laws are what make the plan's fixpoint well defined: extensive
    /// plus a finite domain is why it terminates, and commutative plus
    /// associative is why the order uses are visited in cannot change the
    /// answer. Asserting them is cheaper and stronger than enumerating the
    /// results — the domain is 8 elements, so the laws are checked exhaustively.
    #[test]
    fn join_obeys_the_lattice_laws() {
        for a in all_placements() {
            assert_eq!(a.join(a), a, "idempotent");
            for b in all_placements() {
                assert_eq!(a.join(b), b.join(a), "commutative");
                // Extensive: joining can only add requirements.
                let j = a.join(b);
                assert!(j.shared() >= a.shared() && j.shared() >= b.shared());
                assert!(j.interior_mutable() >= a.interior_mutable());
                assert!(j.sync() >= a.sync() && j.sync() >= b.sync());
                for c in all_placements() {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)), "associative");
                }
            }
        }
    }

    /// The wrapping is derived from the axes, so each layer appears exactly when
    /// its axis says it should — checked as a property over the whole domain
    /// rather than as a table of eight expected strings.
    #[test]
    fn wrapping_follows_the_axes() {
        for placement in all_placements() {
            let wrapped = placement.wrap("T".to_string());

            assert_eq!(
                wrapped.contains("Rc<") || wrapped.contains("Arc<"),
                placement.shared(),
                "a handle appears exactly when the value is shared: {placement:?} -> {wrapped}"
            );
            assert_eq!(
                wrapped.contains("RefCell<") || wrapped.contains("Mutex<"),
                placement.shared() && placement.interior_mutable(),
                "a cell appears exactly when a shared value is mutated: {placement:?} -> {wrapped}"
            );
            // One `sync` bit picks both, so they can never disagree.
            if placement.shared() {
                assert_eq!(
                    wrapped.contains("std::sync::Arc<"),
                    placement.sync(),
                    "the atomic handle is used exactly when sync is required"
                );
            }
            if placement.shared() && placement.interior_mutable() {
                assert_eq!(
                    wrapped.contains("std::sync::Mutex<"),
                    placement.sync(),
                    "the lock and the handle agree on sync by construction"
                );
            }
            // The cell nests inside the handle, never the other way round.
            if let (Some(handle), Some(cell)) = (placement.handle_path(), placement.cell_path()) {
                assert!(
                    wrapped.find(handle).unwrap() < wrapped.find(cell).unwrap(),
                    "the handle is outermost: {wrapped}"
                );
            }
        }
    }

    /// The type form and the construction form must nest identically.
    ///
    /// `Rc<RefCell<T>>` has to be built by `Rc::new(RefCell::new(v))`, never the
    /// other way round. Deriving both from the same axes is what makes that
    /// true; asserting it is what keeps it true.
    #[test]
    fn the_type_and_construction_forms_nest_the_same_way() {
        for placement in all_placements() {
            let ty = placement.wrap("T".to_string());
            let value =
                crate::emit::emit_expr(&crate::slot_render::storage_placement_construction_expr(
                    placement,
                    crate::rust_ir::RustExpr::Var("v".to_string()),
                ));
            for path in [placement.handle_path(), placement.cell_path()]
                .into_iter()
                .flatten()
            {
                assert_eq!(
                    ty.contains(&format!("{path}<")),
                    value.contains(&format!("{path}::new(")),
                    "{placement:?}: {path} appears in one form and not the other"
                );
            }
            if let (Some(handle), Some(cell)) = (placement.handle_path(), placement.cell_path()) {
                assert!(
                    value.find(handle).unwrap() < value.find(cell).unwrap(),
                    "the handle is outermost in the construction too: {value}"
                );
            }
            // An unshared value is constructed exactly as written.
            if !placement.shared() {
                assert_eq!(value, "v");
            }
        }
    }

    /// An unshared value is never wrapped, whatever the other axes say.
    #[test]
    fn an_unshared_value_is_held_inline() {
        for placement in all_placements().into_iter().filter(|p| !p.shared()) {
            assert_eq!(placement.wrap("T".to_string()), "T");
            assert_eq!(placement.handle_path(), None);
            assert_eq!(placement.cell_path(), None);
        }
    }
}

#[cfg(test)]
mod constructor_publication_storage_tests {
    use super::*;
    fn planned(source: &str, owner: &str) -> TypeStorageFacts {
        let parsed = crate::parser::parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage_with_facts(&resolved.program, &resolved.facts);
        plan_storage_strategies_from_facts(&resolved.program, &usage, &resolved.facts).facts(owner).unwrap().clone()
    }
    #[test]
    fn constructor_publication_direct_alias_demands_header_and_construction_cell() {
        let facts = planned("class Node { Node alias; Node() { alias = this; } }", "Node");
        assert!(facts.constructor_self_escapes());
        assert!(facts.constructor_mutates_canonical_self());
        assert!(!facts.mutated(), "construction writes are distinct from later method mutation");
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
        assert_eq!(facts.placement(), StoragePlacement::new(true, true, false));
    }
    #[test]
    fn constructor_publication_local_cast_and_own_receiver_aliases_keep_identity() {
        for body in ["Node same = this; alias = same;", "Object same = (Object)this; this.alias = (Node)same;", "Node same = this; same.alias = same;"] {
            let facts = planned(&format!("class Node {{ Node alias; Node() {{ {body} }} }}"), "Node");
            assert!(facts.constructor_self_escapes(), "{body}: {facts:?}");
            assert!(facts.constructor_mutates_canonical_self());
            assert!(facts.placement().interior_mutable());
        }
    }
    #[test]
    fn constructor_publication_parameter_rebind_and_replaced_alias_do_not_publish_self() {
        for body in ["alias = this;", "Node local = this; local = other; this.alias = local;"] {
            let facts = planned(&format!("class Node {{ Node alias; Node(Node alias, Node other) {{ {body} }} }}"), "Node");
            assert!(!facts.constructor_self_escapes(), "local binding is not a field publication: {body}: {facts:?}");
            assert!(!facts.constructor_mutates_canonical_self());
        }
        let scalar = planned("class Scalar { int value; Scalar(int next) { value = next; } }", "Scalar");
        assert!(!scalar.constructor_self_escapes()); assert!(!scalar.constructor_mutates_canonical_self());
        assert_eq!(scalar.strategy(), StorageStrategy::Value);
    }
    #[test]
    fn constructor_publication_implicit_constructor_field_initializer_uses_early_header() {
        let facts = planned("class Node { Node alias = this; int value = 3; }", "Node");
        assert!(facts.constructor_self_escapes()); assert!(facts.constructor_mutates_canonical_self());
        assert_eq!(facts.strategy(), StorageStrategy::SharedLocal);
        let observer = planned("class Node { int a = observe(this); int value = 3; static int observe(Node n) { return n.value; } }", "Node");
        assert!(observer.constructor_self_escapes(), "source-known observer sees the default construction frame");
        assert!(observer.constructor_mutates_canonical_self());
    }
    #[test]
    fn constructor_publication_branch_and_loop_aliases_are_may_identity_flows() {
        for body in [
            "Node local = other; if (choose) local = this; alias = local;",
            "Node local = other; for (int i = 0; i < 2; i++) { alias = local; local = this; }",
            "Node local = this; boolean ignored = choose && ((local = other) != null); alias = local;",
        ] {
            let facts = planned(&format!("class Node {{ Node alias; Node(Node other, boolean choose) {{ {body} }} }}"), "Node");
            assert!(facts.constructor_self_escapes(), "{body}: {facts:?}");
            assert!(facts.constructor_mutates_canonical_self());
        }
    }
    #[test]
    fn constructor_publication_do_while_condition_observes_body_alias_first() {
        let facts = planned("class Node { Node() { Node same = null; do { same = this; } while (take(same)); } static boolean take(Node value) { return false; } }", "Node");
        assert!(facts.constructor_self_escapes(), "body alias is published by the first do-while condition: {facts:?}");
        assert!(facts.placement().shared());
    }
    #[test]
    fn constructor_publication_while_condition_observes_later_iteration_alias() {
        let facts = planned("class Node { Node() { Node same = null; while (take(same)) { same = this; } } static boolean take(Node value) { return value == null; } }", "Node");
        assert!(facts.constructor_self_escapes(), "condition must be revisited after body alias flow: {facts:?}");
        assert!(facts.placement().shared());
    }
    #[test]
    fn constructor_publication_implicit_field_lambda_capture_respects_shadowing() {
        let field = planned("class Node { int value; java.util.function.IntSupplier f = () -> value; }", "Node");
        assert!(field.constructor_self_escapes(), "bare instance-field capture retains receiver: {field:?}");
        let shadow = planned("class Node { int value; java.util.function.IntSupplier f; Node(int value) { f = () -> value; } }", "Node");
        assert!(!shadow.constructor_self_escapes(), "parameter capture does not retain receiver: {shadow:?}");
    }
    #[test]
    fn constructor_publication_switch_fallthrough_preserves_alias() {
        let facts = planned("class Node { Node(int x) { Node same = null; switch(x) { case 0: same = this; case 1: take(same); } } static void take(Node value) {} }", "Node");
        assert!(facts.constructor_self_escapes(), "fallthrough publishes previous case alias: {facts:?}");
    }
    #[test]
    fn constructor_publication_exception_prefix_preserves_alias_and_normal_kills() {
        for suffix in ["catch(RuntimeException e) { take(same); }", "finally { take(same); }"] {
            let facts = planned(&format!("class Node {{ Node(Node other) {{ Node same = null; try {{ same = this; fail(); same = other; }} {suffix} }} static void fail() {{}} static void take(Node value) {{}} }}"), "Node");
            assert!(facts.constructor_self_escapes(), "abrupt exit observes intermediate alias: {suffix}: {facts:?}");
        }
        let killed = planned("class Node { Node(Node other) { Node same = this; same = other; take(same); } static void take(Node value) {} }", "Node");
        assert!(!killed.constructor_self_escapes(), "ordinary alias kills stay precise: {killed:?}");
    }
    #[test]
    fn constructor_publication_static_reach_and_join_preserve_sync_independently() {
        let local = planned("class Node { Node alias; Node() { alias = this; } }", "Node");
        let global = planned("class Node { static Node GLOBAL = new Node(); Node alias; Node() { alias = this; } }", "Node");
        assert_eq!(global.placement(), StoragePlacement::new(true, true, true));
        let mut joined = TypeStorageFacts::default().with_static_reachable(true); joined.join(local);
        assert!(joined.constructor_self_escapes()); assert!(joined.constructor_mutates_canonical_self());
        assert_eq!(joined.placement(), global.placement());
    }
    #[test]
    fn constructor_publication_does_not_attribute_anonymous_own_this_to_enclosing_owner() {
        let facts = planned("class Outer { Object make; Outer() { make = new Object() { Object alias = this; }; } }", "Outer");
        assert!(!facts.constructor_self_escapes(), "anonymous this has a different owner: {facts:?}");
        assert!(!facts.constructor_mutates_canonical_self());
        let captured = planned("class Node { Runnable action; Node() { Node same = this; action = () -> { same.toString(); }; } }", "Node");
        assert!(captured.constructor_self_escapes()); assert!(captured.constructor_mutates_canonical_self());
    }
}

#[cfg(test)]
mod source_interface_materialization_storage_tests {
    use super::*;
    fn planned(source: &str) -> (Program, StoragePlan) {
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let usage=crate::usage::analyze_usage_with_facts(&resolved.program,&resolved.facts);
        let plan=plan_storage_strategies_from_facts(&resolved.program,&usage,&resolved.facts);
        (resolved.program,plan)
    }
    #[test]
    fn source_interface_materialization_array_only_demands_canonical_mutable_owner() {
        let (_,plan)=planned("interface Provider { int next(); } class Counter implements Provider { int n; public int next(){ return ++n; } } class Use { static Object make(){ return new Provider[]{new Counter()}; } }");
        let counter=plan.facts("Counter").unwrap();
        assert!(counter.locally_aliased(),"array materialization supplies independent alias demand: {counter:?}");
        assert_eq!(counter.placement(),StoragePlacement::new(true,true,false));
    }
    #[test]
    fn source_interface_materialization_cast_only_is_collected_independently_of_object_rescue() {
        let (program,plan)=planned("interface Provider { int next(); } class Counter implements Provider { int n; public int next(){ return ++n; } } class Use { static Object make(){ return (Provider)new Counter(); } }");
        let used=source_interfaces_used_as_value_types(&program,&BTreeSet::from(["Provider".into()]));
        assert!(used.contains("Provider"));
        assert!(plan.facts("Counter").unwrap().locally_aliased());
        assert!(plan.facts("Counter").unwrap().placement().shared());
    }
    #[test]
    fn source_interface_materialization_unused_queries_do_not_demand_storage() {
        let (_,plan)=planned("interface Provider { int next(); } class Counter implements Provider { int n; public int next(){ return ++n; } } class Use { static boolean query(Object value){ return value instanceof Provider; } static Class<?> type(){ return Provider.class; } }");
        let counter=plan.facts("Counter").unwrap();
        assert!(!counter.locally_aliased(),"queries do not construct interface views: {counter:?}");
        assert!(!counter.placement().shared());
    }
    #[test]
    fn source_interface_materialization_respects_distinct_source_owner_identity() {
        let (_,plan)=planned("class Left { interface Provider { int next(); } static class Counter implements Provider { int n; public int next(){return ++n;} } static Object make(){return new Provider[]{new Counter()};} } class Right { interface Provider { int next(); } static class Counter implements Provider { int n; public int next(){return ++n;} } }");
        assert!(plan.facts("Left.Counter").unwrap().placement().shared());
        assert!(!plan.facts("Right.Counter").unwrap().placement().shared());
    }
    #[test]
    fn source_interface_materialization_array_only_emits_canonical_header_copies() {
        // Full lowering uses a deep recursive source/runtime tree. Keep the
        // probe's stack explicit, like the other actual-emission contracts.
        std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let translated = crate::translate_source(r#"
                class ArrayOnly {
                    interface Provider { int next(); }
                    static class Counter implements Provider {
                        int value;
                        public int next() { return ++value; }
                    }
                    static Object make() { return new Provider[]{new Counter()}; }
                }
            "#);
            assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
            let rust = translated.rust;
            // Anchor exact source owner before selecting method names shared
            // by emitted runtime support and unrelated source implementations.
            let counter = rust.split_once("impl ArrayOnly_Counter {")
                .expect("source Counter implementation").1
                .split_once("\n}\n").expect("Counter implementation end").0;
            assert!(counter.contains("pub fn next_with_outer(__java_self: std::rc::Rc<std::cell::RefCell<ArrayOnly_Counter>>"), "{counter}");
            let provider = rust.split_once("impl ArrayOnly_Provider for std::rc::Rc<std::cell::RefCell<ArrayOnly_Counter>> {")
                .expect("Provider implemented by canonical Counter header").1
                .split_once("\n}\n").expect("Provider implementation end").0;
            assert!(provider.contains("fn clone_any(&self) -> std::boxed::Box<dyn std::any::Any> { std::boxed::Box::new(std::clone::Clone::clone(self)) }"), "{provider}");
            assert!(provider.contains("fn clone_box(&self) -> std::boxed::Box<dyn ArrayOnly_Provider> { std::boxed::Box::new(std::clone::Clone::clone(self)) }"), "{provider}");
            assert!(!rust.contains("impl ArrayOnly_Provider for ArrayOnly_Counter {"), "inline payload must not implement the retained Provider ABI");
            let make = rust.split_once("impl ArrayOnly {")
                .expect("source ArrayOnly implementation").1
                .split_once("pub fn make").expect("source factory method").1;
            assert!(make.contains("std::convert::Into::<Box<dyn ArrayOnly_Provider>>::into(std::rc::Rc::new(std::cell::RefCell::new(ArrayOnly_Counter::new())))"), "array elements must convert canonical headers through the selected source interface adapter: {make}");
        }).expect("spawn emission contract").join().expect("emission contract passed");
    }

    #[test]
    fn source_interface_materialization_pattern_binding_demands_canonical_owner() {
        let (program,plan)=planned("interface Provider { int next(); } class Counter implements Provider { int n; public int next(){return ++n;} } class Use { static int read(Object value){ if(value instanceof Provider provider){return provider.next();} return -1; } }");
        let mut found_binding=false;
        crate::semantic_analysis::walk_program_exprs(&program,&mut |expr| {
            found_binding |= matches!(expr,Expr::InstanceOf{binding:Some(_),..});
        });
        assert!(found_binding,"resolved source retains actual pattern binding");
        let used=source_interfaces_used_as_value_types(&program,&BTreeSet::from(["Provider".into()]));
        assert!(used.contains("Provider"),"pattern produces typed Provider reference");
        let counter=plan.facts("Counter").unwrap();
        assert!(counter.locally_aliased(),"bound view requires canonical reference ABI: {counter:?}");
        assert_eq!(counter.placement(),StoragePlacement::new(true,true,false));
    }

}
#[cfg(test)]
mod rebound_source_receiver_storage_tests {
    use super::*;

    fn plan(source: &str) -> StoragePlan {
        let parsed = crate::parser::parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors());
        let usage = crate::usage::analyze_usage(&resolved.program);
        plan_storage_strategies(&resolved.program, &usage)
    }

    #[test]
    fn rebound_source_receiver_storage_retains_original_invocation_owner() {
        let source = include_str!("../tests/fixtures/SourceReboundReceiverProbe.java");
        let storage = plan(source);
        assert_eq!(
            storage.strategy("SourceReboundReceiverProbe_Cell"),
            StorageStrategy::SharedImmutable
        );
        assert!(
            storage
                .facts("SourceReboundReceiverProbe_Cell")
                .unwrap()
                .locally_aliased()
        );
    }

    #[test]
    fn rebound_source_receiver_storage_reuses_mutable_and_sync_joins() {
        for (prefix, expected) in [
            ("", StorageStrategy::SharedLocal),
            ("static Cell root;", StorageStrategy::SharedSync),
        ] {
            let source = format!(
                "class Cell {{ int n; Cell(int n) {{ this.n=n; }} int add(int x) {{ this.n=this.n+x;return n; }} }} class Use {{ {prefix} static int run() {{ Cell p=new Cell(1); return p.add((p=new Cell(9)).n); }} }}"
            );
            assert_eq!(plan(&source).strategy("Cell"), expected);
        }
    }

    #[test]
    fn rebound_source_receiver_storage_static_and_no_write_controls_remain_values() {
        for method in [
            "int add(int x) {return n+x;}",
            "static int add(int x) {return x;}",
        ] {
            let argument = if method.starts_with("static") {
                "(p=new Cell(9)).n"
            } else {
                "1"
            };
            let source = format!(
                "class Cell {{ int n;Cell(int x) {{n=x;}} {method} }} class Use {{static int run() {{Cell p=new Cell(1);return p.add({argument});}}}}"
            );
            assert_eq!(plan(&source).strategy("Cell"), StorageStrategy::Value);
        }
    }

    #[test]
    fn rebound_source_receiver_storage_uses_current_lexical_local_type() {
        let source = "class Cell {int n; int add(int x){return n+x;}} class Other {int n;int add(int x){return n+x;}} class Use {static int one(){Cell p=new Cell();return p.add(1);} static int two(){Other p=new Other();return p.add((p=new Other()).n);}}";
        let storage = plan(source);
        assert_eq!(storage.strategy("Cell"), StorageStrategy::Value);
        assert_eq!(storage.strategy("Other"), StorageStrategy::SharedImmutable);
    }

    #[test]
    fn rebound_source_receiver_storage_does_not_execute_deferred_lambda_writes() {
        let parsed = crate::parser::parse_java_source(
            "class Cell {} class Use { static void run() { java.util.function.Function<Cell,Cell> f = p -> p = new Cell(); } }",
        );
        let mut checked = false;
        for owner in &parsed.program.types {
            for member in &owner.members {
                let Member::Method(method) = member else {
                    continue;
                };
                let Some(body) = &method.body else {
                    continue;
                };
                for stmt in &body.statements {
                    if let Stmt::VarDecl {
                        initializer: Some(expr @ Expr::Lambda { .. }),
                        ..
                    } = stmt
                    {
                        assert!(!argument_rebinds_local(expr, "p"));
                        checked = true;
                    }
                }
            }
        }
        assert!(checked);
    }
}

#[cfg(test)]
mod qualified_descriptor_authority_tests {
    use super::*;
    fn plan(source:&str)->StoragePlan {
        let p=crate::parser::parse_java_source(source);let r=crate::resolve::resolve_program(&p.program,p.diagnostics);assert!(!r.diagnostics.has_errors());
        let sem=crate::semantic_analysis::analyze_program(&r.program,&r.facts,&FactSet::default());
        plan_storage_strategies_from_facts(&r.program,&sem.usage,&r.facts)
    }
    #[test]
    fn qualified_descriptor_native_exception_does_not_root_same_leaf_source_family() {
        let p=plan("class ParseException extends Exception {} class MissingOptionException extends ParseException {} class TypeHandler { static TypeHandler DEFAULT=new TypeHandler(); } class Option { static Option[] EMPTY={}; } interface Converter<T,E extends Throwable>{T apply(String s) throws E;} class Host {static Converter<java.util.Date,java.text.ParseException> DATE;}");
        for name in ["ParseException","MissingOptionException"] {assert!(!p.facts(name).unwrap().static_reachable(),"{name}: {p:?}");}
        for name in ["TypeHandler","Option"] {assert!(p.facts(name).unwrap().static_reachable(),"{name}: {p:?}");}
    }
    #[test]
    fn qualified_descriptor_real_source_fields_and_generic_retention_remain_authoritative() {
        // Generic retention policy is unchanged: source E still participates.
        let p=plan("package app; class ParseException extends Exception {} class Child extends ParseException {} interface Callback<T,E extends Throwable>{T apply(String s) throws E;} class Host {static Callback<Object,app.ParseException> source;}");
        assert!(p.facts("ParseException").unwrap().static_reachable());assert!(p.facts("Child").unwrap().static_reachable());
        let p=plan("package javax.application; class Provider {} class Holder {static javax.application.Provider provider;}");
        assert!(p.facts("Provider").unwrap().static_reachable());
    }
    #[test]
    fn qualified_descriptor_source_canonical_binary_and_nested_aliases_are_indexed() {
        let p=crate::parser::parse_java_source("package app; class Outer {static class Value{}} class Value{} class Host{}").program;
        let mut names=SourceStorageNames::new(&p);for t in &p.types {collect_all_source_type_names(t,&mut names);}
        let nested=match &p.types[0].members[0] {Member::Type(t)=>t,_=>panic!()};
        for alias in ["app.Outer.Value","app.Outer$Value","Outer.Value"] {assert_eq!(declared_type_name_from_name(alias,&names),Some(nested.name.clone()),"{alias}");}
        assert_eq!(declared_type_name_from_name("java.future.Value",&names),None);
        assert_eq!(declared_type_name_from_name("other.Value",&names),None);
    }
    #[test]
    fn qualified_descriptor_storage_subsets_reuse_invocation_identity_inventory() {
        let p=crate::parser::parse_java_source("package app; interface View {} class Child implements View {} class Host {}").program;
        let names=SourceStorageNames::new(&p);
        let classes=names.with_names(BTreeSet::from(["Host".into()]));
        let callbacks=classes.with_names(BTreeSet::from(["java.util.function.Supplier".into()]));
        assert!(std::sync::Arc::ptr_eq(&names.aliases,&callbacks.aliases));
        assert!(std::sync::Arc::ptr_eq(&names.all_names,&callbacks.all_names));
        assert_eq!(source_type_decl(&p,"app.View",&callbacks).map(|t|t.name.as_str()),Some("View"));
        assert_eq!(source_type_decl(&p,"java.future.View",&callbacks).map(|t|t.name.as_str()),None);
        assert_eq!(source_type_decl_for_owner_context(&p,"Child","View",&classes).map(|t|t.name.as_str()),Some("View"));
    }
}

#[cfg(test)]
mod qualified_descriptor_inherited_storage_tests {
    use super::*;
    #[test]
    fn qualified_descriptor_inherited_static_and_nonstatic_fields_retain_actual_owners() {
        let p=crate::parser::parse_java_source("package p; class Base{public static class Context{} public class Inner{}} class Sub extends Base{} class Use{static p.Sub.Context retained;static p.Sub.Inner inner;}");
        let r=crate::resolve::resolve_program(&p.program,p.diagnostics);let sem=crate::semantic_analysis::analyze_program(&r.program,&r.facts,&FactSet::default());let plan=plan_storage_strategies_from_facts(&r.program,&sem.usage,&r.facts);
        for name in ["Base.Context","Base.Inner"] {assert!(plan.facts(name).unwrap().static_reachable(),"{name}: {plan:?}");}
        assert!(!plan.facts("Sub").unwrap().static_reachable(),"a type qualifier is not an outer instance");
    }
}

#[cfg(test)]
mod qualified_descriptor_native_callback_review_tests {
    use super::*;
    fn plan(source:&str)->StoragePlan{let p=crate::parser::parse_java_source(source);let r=crate::resolve::resolve_program(&p.program,p.diagnostics);assert!(!r.diagnostics.has_errors());let s=crate::semantic_analysis::analyze_program(&r.program,&r.facts,&FactSet::default());plan_storage_strategies_from_facts(&r.program,&s.usage,&r.facts)}
    #[test]
    fn qualified_descriptor_native_callback_spelling_keeps_static_factory_capture_domain() {
        for (short,qualified) in [("IntSupplier","java.util.function.IntSupplier"),("Supplier<Integer>","java.util.function.Supplier<Integer>")] {
            for (field,result) in [(short,short),(qualified,qualified),(short,qualified),(qualified,short)] {
                let source=format!("import java.util.function.*;class Cell{{int value;}}class Host{{static {field} ROOT=factory();static {result} factory(){{Cell cell=new Cell();return ()->++cell.value;}}}}");let p=plan(&source);assert!(p.facts("Cell").unwrap().threaded(),"{field}/{result}: {p:?}");assert!(p.placement("Cell").sync());
            }
        }
    }
    #[test]
    fn qualified_descriptor_native_callback_graph_does_not_admit_source_same_leaf_owner() {
        let p=plan("interface Supplier<T>{T get();}class NativeCell{int value;}class SourceCell{int value;}class Host{static java.util.function.Supplier<Integer> ROOT=nativeFactory();static java.util.function.Supplier<Integer> nativeFactory(){NativeCell c=new NativeCell();return ()->++c.value;}static Supplier<Integer> sourceFactory(){SourceCell c=new SourceCell();return ()->++c.value;}}");
        assert!(p.facts("NativeCell").unwrap().threaded());assert!(!p.facts("SourceCell").unwrap().threaded(),"{p:?}");
        assert!(!p.native_capture_targets.keys().any(|(origin,_)|matches!(origin,crate::facts::CaptureOrigin::Method{method_name,..}if method_name=="sourceFactory")));
    }
}

#[cfg(test)]
mod checked_split_sequence_ingress_tests {
    use super::*;
    const SEQ:&str=r#"class Seq implements java.lang.CharSequence {
        public int length(){return 1;} public char charAt(int i){return 'x';}
        public java.lang.CharSequence subSequence(int a,int b){return "x".subSequence(a,b);}
        public String toString(){return "x";}
    }"#;
    fn planned(source:&str)->StoragePlan {
        let parsed=crate::parser::parse_java_source(source);
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.extend_from(resolved.facts);
        let usage=crate::usage::analyze_usage_with_facts(&resolved.program,&facts);
        plan_storage_strategies_from_facts(&resolved.program,&usage,&facts)
    }
    #[test]
    fn checked_split_sequence_ingress_fresh_new_uses_actual_native_formal() {
        let source=format!("import java.util.regex.Pattern; {SEQ} class Use {{static String[] run(){{Pattern p=Pattern.compile(\"x\");return p.split(new Seq());}}}} ");
        let plan=planned(&source);let p=plan.facts("Seq").unwrap();
        assert!(p.borrowed_object_dispatch,"{p:?}");assert!(plan.placement("Seq").shared());assert!(!plan.placement("Seq").sync());
    }
    #[test]
    fn checked_split_sequence_ingress_declarations_returns_conditionals_and_source_formals() {
        for body in [
            "java.lang.CharSequence value = new Seq();",
            "void make(){java.lang.CharSequence value = new Seq();}",
            "java.lang.CharSequence value; void set(){value=new Seq();}",
            "java.lang.CharSequence make(boolean flag){return flag?new Seq():null;}",
            "void accept(java.lang.CharSequence value){} void invoke(){accept(new Seq());}",
        ] {
            let plan=planned(&format!("{SEQ} class Use {{{body}}}"));
            assert!(plan.facts("Seq").unwrap().borrowed_object_dispatch,"{body}");
        }
    }
    #[test]
    fn checked_split_sequence_ingress_source_shadow_and_unknown_facet_decline() {
        let shadow=planned("interface CharSequence {} class Seq implements CharSequence {} class Pattern {String[] split(CharSequence value){return null;}} class Use {static String[] run(){Pattern p=new Pattern();return p.split(new Seq());}}");
        assert!(!shadow.facts("Seq").unwrap().borrowed_object_dispatch);
        let unknown=planned("class Parent {} class Seq extends Parent {} class Use {java.lang.CharSequence make(){return (java.lang.CharSequence)new Seq();}}");
        assert!(!unknown.facts("Seq").unwrap().borrowed_object_dispatch);
    }
    #[test]
    fn checked_split_sequence_ingress_method_binder_does_not_become_same_leaf_class() {
        let decl=SEQ.replace("class Seq ","class T ");
        let plan=planned(&format!("import java.util.regex.Pattern; {decl} class Use {{static <T extends java.lang.CharSequence> String[] run(T value){{Pattern p=Pattern.compile(\"x\");return p.split(value);}}}}"));
        assert!(!plan.facts("T").unwrap().borrowed_object_dispatch);
        let plan=planned(&format!("import java.util.regex.Pattern; {decl} class Use {{static <T extends java.lang.CharSequence> String[] run(T value){{Pattern p=Pattern.compile(\"x\");return p.split(value);}} static String[] concrete(){{Pattern p=Pattern.compile(\"x\");return p.split(new T());}}}}"));
        assert!(plan.facts("T").unwrap().borrowed_object_dispatch,"binder scope must end before the next callable");
    }
    #[test]
    fn checked_split_sequence_ingress_sync_result_does_not_upgrade_input() {
        let plan=planned(&format!("import java.util.regex.Pattern; {SEQ} class Use {{static String[] output;static void run(){{Pattern p=Pattern.compile(\"x\");output=p.split(new Seq());}}}}"));
        assert!(plan.placement("Seq").shared());assert!(!plan.placement("Seq").sync());
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        assert!(!facts.native_retained_inputs.values().any(|contract|contract.rust_path.starts_with("Pattern::split_")));
    }
}

#[cfg(test)]
mod checked_split_sequence_formal_catalog_tests {
    use super::*;
    #[test]
    fn checked_split_sequence_ingress_formal_requires_unambiguous_exact_arity() {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        let model=facts.external_api_argument_effect_facts.iter().find(|effect|effect.receiver_type.as_deref()==Some("Pattern")&&effect.method_name=="split"&&effect.arg_count==Some(1)&&effect.parameter_index==0).cloned().expect("native descriptor");
        let key=model.callable_key().unwrap();
        assert!(native_sequence_ingress_formals(&facts).get(&key).is_some_and(|p|p.contains_key(&0)));
        let mut conflict=model.clone();conflict.parameter_type=Some(JavaType::String);facts.external_api_argument_effect_facts.push(conflict);
        assert!(!native_sequence_ingress_formals(&facts).get(&key).is_some_and(|p|p.contains_key(&0)),"same-key differing formal types are no positive certificate");
        facts.external_api_argument_effect_facts.retain(|effect|effect.receiver_type.as_deref()!=Some("Pattern")||effect.method_name!="split");
        let mut generic=model;generic.arg_count=None;facts.external_api_argument_effect_facts.push(generic);
        assert!(!native_sequence_ingress_formals(&facts).get(&key).is_some_and(|p|p.contains_key(&0)),"universal arity cannot create this formal");
    }
}

#[cfg(test)]
#[path = "storage_strategy_source_callback_capture_tests.rs"]
mod source_callback_capture_contracts;
