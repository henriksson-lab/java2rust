//! Materialize class-initializer bodies as internal callables so ordinary
//! binding, storage, liveness and exception analysis owns their contracts.
use crate::java_ir::{
    Block, Expr, FieldDecl, JavaType, Member, MethodDecl, Modifier, Program, StaticInitBlock, Stmt, TypeDecl,
};

#[path = "class_initialization_plan.rs"]
pub(crate) mod plan;

// Not a Java identifier: source declarations cannot impersonate this method.
const INITIALIZER_NAME: &str = "<clinit>";
pub(crate) const ENSURE_NAME: &str = "<ensure_initialized>";
pub(crate) const ENSURE_RUST_NAME: &str = "__java_class_init";
pub(crate) const CHECKSUM_OWNER: &str = "java.util.zip.Checksum";

/// Recursive active uses can observe the JVM-prepared null before an ordered
/// initializer writes even a final reference. Constant variables are prepared
/// with their constant value instead and have no such transient null state.
pub(crate) fn reference_field_requires_prepared_null(owner: &TypeDecl, field: &FieldDecl) -> bool {
    field.modifiers.contains(&Modifier::Static)
        && !matches!(crate::types::without_nullable(&field.ty), JavaType::Primitive(_) | JavaType::Void)
        && !crate::item_assembly::static_final_field_has_associated_const(owner, field)
}

/// Finite prerequisite contract of the current native kernel. The pinned JDK19
/// startup observation and interface surfaces are recorded in A898. This is not
/// an absence rule for other external classes, nor a class-loading permission.
pub(crate) fn native_prerequisite_is_ready(owner: &str) -> bool {
    matches!(owner,
        "java.lang.Object" | "java.lang.Enum" | "java.lang.Record"
        | "java.lang.Throwable" | "java.lang.Exception" | "java.lang.RuntimeException"
        | "java.lang.Error" | "java.lang.Number" | "java.lang.CharSequence"
        | "java.util.Comparator")
}

/// A finite native initialization operation proved empty, rather than assumed
/// to have run at startup. JDK19 java.base Consumer.class has no fields,
/// superinterfaces or <clinit>; its default andThen body runs only on invocation.
/// Class SHA256: f7b7d7bc6da1fefab56b8ce267a850c20cdded2d63466d89c198724f14ad15fc.
/// This grants no descriptor or initialization claim for another SAM/name.
pub(crate) fn native_prerequisite_has_empty_initializer(owner: &str) -> bool {
    owner == "java.util.function.Consumer"
}

pub(crate) fn native_external_interface_descriptor(owner: &str) -> Option<plan::ExternalInterfaceDescriptor> {
    let declares_default_methods = match owner {
        "java.io.Serializable" | "java.lang.Cloneable" | "java.lang.Comparable"
        | "java.util.function.Supplier" => false,
        "java.util.Comparator" | "java.lang.CharSequence"
        | "java.util.function.Consumer" => true,
        _ => return None,
    };
    Some(plan::ExternalInterfaceDescriptor { superinterfaces: Vec::new(), declares_default_methods })
}

// JDK19 java.base metadata: UnaryOperator.class SHA256
// e0f5ddc7a208db97f36c91858497a436284095a1843172e5282a68c82adbb0d1;
// Function.class SHA256
// af3bbc8f884c0a747c4a2d6ae6c704d9d3ed5f58252e9221afe8ddb026036777.
// UnaryOperator declares no default methods; its immediate parent Function
// declares compose/andThen. Neither classfile has fields or <clinit>. This is
// an empty-initializer proof, not startup readiness or a SAM-prefix rule.
fn native_function_initialization_backend(owner: &str, facts: &crate::facts::FactSet) -> bool {
    let owners: &[&str] = match owner {
        "java.util.function.UnaryOperator" => &[
            "java.util.function.UnaryOperator", "java.util.function.Function",
        ],
        "java.util.function.Function" => &["java.util.function.Function"],
        _ => return false,
    };
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    owners.iter().all(|owner| {
        crate::native_operation_backend::default_owner(owner, facts)
            && effective.native_functional_carrier(&JavaType::Named {
                name: (*owner).into(), args: Vec::new(),
            }).is_some()
    })
}

// JDK19 java.base Spliterator and its four nested interfaces all declare
// defaults, including compiler-generated bridge defaults. Spliterator's int
// flags are ConstantValue fields; none of these five classfiles has <clinit>.
// Preserve the actual immediate hierarchy: primitive specializations extend
// OfPrimitive, not Spliterator directly. This metadata does not grant a method
// implementation or startup readiness. Classfile hashes are retained in the
// RNG client-api entry checkpoint.
fn native_spliterator_superinterfaces(owner: &str) -> Option<&'static [&'static str]> {
    Some(match owner {
        "java.util.Spliterator" => &[],
        "java.util.Spliterator.OfPrimitive" => &["java.util.Spliterator"],
        "java.util.Spliterator.OfInt" | "java.util.Spliterator.OfLong"
        | "java.util.Spliterator.OfDouble" => &["java.util.Spliterator.OfPrimitive"],
        _ => return None,
    })
}

fn native_spliterator_initialization_backend(owner: &str, facts: &crate::facts::FactSet) -> bool {
    let Some(parents) = native_spliterator_superinterfaces(owner) else { return false; };
    crate::native_operation_backend::default_owner(owner, facts)
        && parents.iter().all(|parent| native_spliterator_initialization_backend(parent, facts))
}

/// The graph's actual selected facts own native prerequisite discharge. Pure
/// metadata helpers above retain their previous finite surface for callers
/// that do not provide a selected backend.
pub(crate) fn native_external_interface_descriptor_with_facts(
    owner: &str, facts: &crate::facts::FactSet,
) -> Option<plan::ExternalInterfaceDescriptor> {
    // Pinned JDK19 Checksum declares two defaults, no immediate parents and
    // no fields. Its initializer reads the generated assertion companion.
    // Checksum.class: 955aa1b7e4c6d11494d7bbd65932fc100ac9f3d05b03477e5873b79a6a41808e.
    if owner == CHECKSUM_OWNER {
        return crate::native_operation_backend::default_owner(owner, facts).then_some(
            plan::ExternalInterfaceDescriptor { superinterfaces: Vec::new(), declares_default_methods: true },
        );
    }
    // Pinned JDK19 java.base classfiles have no fields or <clinit>.
    // Iterable declares forEach and spliterator defaults
    // (f6978fc46dfaa1615432b93868e43daf212a5ba6a8d17a03b260d6afdbee4472).
    // Iterator declares remove and forEachRemaining defaults
    // (ff32faeb07363bf342b80ec0bbbde41d2b7113d0d136394f844f379f8e54dd67).
    // Closeable and its immediate parent AutoCloseable only declare abstract
    // close (db0d3dd80820d5ac8c24fc1637055122aa8226a6e31d9d730acc51b5c1d1d849
    // and ade72a42ad58adf08e36eb182bb30c881105ba60a02bc7580955e398e0254fe4).
    if matches!(owner, "java.util.Iterator" | "java.lang.Iterable" | "java.util.Map"
        | "java.io.Closeable" | "java.lang.AutoCloseable")
    {
        if !crate::native_operation_backend::default_owner(owner, facts) {
            return None;
        }
        return Some(plan::ExternalInterfaceDescriptor {
            superinterfaces: if owner == "java.io.Closeable" {
                vec!["java.lang.AutoCloseable".into()]
            } else {
                Vec::new()
            },
            declares_default_methods: matches!(owner, "java.util.Iterator" | "java.lang.Iterable" | "java.util.Map"),
        });
    }
    // Complete JDK19 java.base surfaces, not a rule for arbitrary interfaces:
    // Appendable.class SHA256
    // 650c419dc3b8948a060b1e66abb88e920914c493a3809735988772912de69f4f;
    // IntSupplier.class SHA256
    // 62edd9993c63cff03743bf24a44b2483f4871141296a86fdad9e85e6595549eb.
    // Both have zero superinterfaces/fields, only abstract methods, and no
    // <clinit>. Implementing classes therefore acquire no initialization
    // prerequisite from either interface. CharSequence, in contrast, declares
    // defaults and must retain its existing initialization prerequisite.
    // JDK19 DoubleFunction declares only apply(double), with no direct
    // superinterface, field, default method or class initializer.
    // SHA-256 6a29ddf7ec447dd7896f9ac9e2d95ffa61390e42bc455a8453dcb734d3c5803c.
    if matches!(owner, "java.lang.Appendable" | "java.util.function.IntSupplier"
        | "java.util.function.DoubleFunction" | "java.lang.CharSequence") {
        if !crate::native_operation_backend::default_owner(owner, facts) { return None; }
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        let ty = JavaType::Named { name: owner.into(), args: Vec::new() };
        let selected = match owner {
            "java.lang.Appendable" => effective.native_appendable_reference_carrier(&ty),
            "java.util.function.IntSupplier" | "java.util.function.DoubleFunction" =>
                effective.native_functional_carrier(&ty).is_some(),
            "java.lang.CharSequence" => effective.native_sequence_reference_carrier(&ty),
            _ => unreachable!(),
        };
        if !selected { return None; }
        return Some(plan::ExternalInterfaceDescriptor {
            superinterfaces: Vec::new(),
            declares_default_methods: owner == "java.lang.CharSequence",
        });
    }
    if let Some(parents) = native_spliterator_superinterfaces(owner) {
        if !native_spliterator_initialization_backend(owner, facts) { return None; }
        return Some(plan::ExternalInterfaceDescriptor {
            superinterfaces: parents.iter().map(|parent| (*parent).into()).collect(),
            declares_default_methods: true,
        });
    }
    if matches!(owner, "java.util.function.UnaryOperator" | "java.util.function.Function") {
        if !native_function_initialization_backend(owner, facts) { return None; }
        return Some(plan::ExternalInterfaceDescriptor {
            superinterfaces: if owner == "java.util.function.UnaryOperator" {
                vec!["java.util.function.Function".into()]
            } else { Vec::new() },
            declares_default_methods: owner == "java.util.function.Function",
        });
    }
    native_external_interface_descriptor(owner)
}

pub(crate) fn native_prerequisite_has_empty_initializer_with_facts(
    owner: &str, facts: &crate::facts::FactSet,
) -> bool {
    // UnaryOperator is traversed for ancestry but is not itself a declared
    // default-method prerequisite of implementing classes.
    // JDK19 IllegalStateException.class SHA256
    // 5c2bc0dcb4883f5dee07cd07c3bde33d16ef59de1b8d81fffac7c17721822a48:
    // only a ConstantValue serialVersionUID and four forwarding constructors;
    // no <clinit>. RuntimeException is an existing ready prerequisite. This
    // proves an empty native operation, not startup readiness of other leaves.
    (owner == "java.lang.IllegalStateException"
        && [owner, "java.lang.RuntimeException", "java.lang.Exception", "java.lang.Throwable"]
            .iter().all(|owner| crate::native_operation_backend::default_owner(owner, facts)))
        // Independently inspected JDK19 ICNE/IllegalArgumentException declare
        // only ConstantValue serialVersionUID static fields and no <clinit>.
        // The instance charsetName payload and String.valueOf constructor are
        // not initialization operations or transparent message constructors.
        || owner == "java.nio.charset.IllegalCharsetNameException"
            && [owner, "java.lang.IllegalArgumentException", "java.lang.RuntimeException",
                "java.lang.Exception", "java.lang.Throwable"]
                .iter().all(|owner| crate::native_operation_backend::default_owner(owner, facts))
        || owner == "java.util.function.Function" && native_function_initialization_backend(owner, facts)
        || matches!(owner, "java.util.Iterator" | "java.lang.Iterable")
            && crate::native_operation_backend::default_owner(owner, facts)
        || native_map_initialization_is_empty(owner, facts)
        || native_spliterator_initialization_backend(owner, facts)
        || owner == "java.io.OutputStream" && native_stock_output_stream_base(facts)
        || matches!(owner, crate::native_gzip_base::OWNER | crate::native_gzip_base::DEFLATER_OUTPUT)
            && crate::native_gzip_base::backend_current(facts)
        || native_filter_stream_initialization_is_empty(owner, facts)
        || native_prerequisite_has_empty_initializer(owner)
}

/// OpenJDK 17's stock filter streams and InputStream have no class
/// initializer. The protected delegates and output close state are instance
/// fields and are initialized by their respective constructors.
fn native_filter_stream_initialization_is_empty(owner: &str, facts: &crate::facts::FactSet) -> bool {
    let prerequisites: &[&str] = match owner {
        "java.io.InputStream" => &[owner, "java.lang.Object"],
        "java.io.FilterInputStream" => &[owner, "java.io.InputStream", "java.lang.Object"],
        "java.io.FilterOutputStream" => &[owner, "java.io.OutputStream", "java.lang.Object"],
        _ => return false,
    };
    prerequisites.iter().all(|owner|
        crate::native_print_writer_original_provider::current(owner, facts))
}

/// OpenJDK 17 OutputStream defines no fields or class initializer. Closeable,
/// Flushable, and AutoCloseable introduce abstract methods only.
pub(crate) fn native_stock_output_stream_base(facts: &crate::facts::FactSet) -> bool {
    // The JDK I/O provider checks the exact namespace, including the stock
    // OutputStream and Object names. An unrelated nested OutputStream
    // facade cannot change the lexical JDK base implementation.
    crate::native_print_writer_original_provider::current("java.io.OutputStream", facts)
        && crate::native_print_writer_original_provider::current("java.lang.Object", facts)
}

/// Pinned JDK19 Map and the AbstractMap/HashMap/LinkedHashMap chain have no
/// class initializers. Map supplies defaults; Cloneable and Serializable
/// do not. This proves initialization only, independently of construction
/// and storage for a subclass.
fn native_map_initialization_is_empty(owner: &str, facts: &crate::facts::FactSet) -> bool {
    let parents: &[&str] = match owner {
        "java.util.Map" => &[],
        "java.util.AbstractMap" => &["java.lang.Object", "java.util.Map"],
        "java.util.HashMap" => &["java.util.AbstractMap", "java.lang.Cloneable", "java.io.Serializable"],
        "java.util.LinkedHashMap" => &["java.util.HashMap"],
        _ => return false,
    };
    crate::native_operation_backend::default_owner(owner, facts)
        && parents.iter().all(|parent| {
            if matches!(*parent, "java.lang.Object" | "java.lang.Cloneable" | "java.io.Serializable") {
                crate::native_operation_backend::default_owner(parent, facts)
            } else {
                native_map_initialization_is_empty(parent, facts)
            }
        })
}

pub(crate) fn is_initializer(method: &MethodDecl) -> bool {
    method.name == INITIALIZER_NAME
}

pub(crate) fn initializer(ty: &TypeDecl) -> Option<&MethodDecl> {
    ty.members.iter().find_map(|member| match member {
        Member::Method(method) if is_initializer(method) => Some(method),
        _ => None,
    })
}

pub(crate) fn requires_initialization(ty: &TypeDecl) -> bool {
    !ty.static_init_blocks.is_empty()
        || initializer(ty).is_some()
        || crate::constructor_plan::enum_requires_instance_initialization(ty)
        || ty.members.iter().any(|member| matches!(member, Member::Field(field)
            if field.modifiers.contains(&Modifier::Static) && field.initializer.is_some()
                && !crate::item_assembly::static_final_field_has_associated_const(ty, field)
                && !field.is_enum_constant()))
}

/// References to original field producers retain their own initializer and
/// callback identity. Materialization copies syntax, never its source context.
#[derive(Clone, Copy)]
pub(crate) enum InitializationStep<'a> { Field(&'a FieldDecl), Block(&'a StaticInitBlock) }
pub(crate) fn ordered_initializers(ty: &TypeDecl) -> Vec<InitializationStep<'_>> {
    let mut steps = Vec::new();
    for index in 0..=ty.members.len() {
        for block in &ty.static_init_blocks {
            if block.member_index == index { steps.push(InitializationStep::Block(block)); }
        }
        if let Some(Member::Field(field)) = ty.members.get(index)
            && field.modifiers.contains(&Modifier::Static)
            && field.initializer.is_some()
            && !crate::item_assembly::static_final_field_has_associated_const(ty, field)
            && (!field.is_enum_constant() || crate::constructor_plan::enum_requires_instance_initialization(ty))
        { steps.push(InitializationStep::Field(field)); }
    }
    steps
}
/// Java ConstantValue classification is independent of the Rust expression
/// representation selected by item assembly. Failed owned membership is an error.
pub(crate) fn ordered_initializers_with_constants<'a>(
    ty: &'a TypeDecl,
    constants: &crate::source_constant_plan::SourceConstantViews<'_>,
) -> Result<Vec<InitializationStep<'a>>, String> {
    use crate::source_constant_plan::FieldConstantSelection;
    use crate::original_java_authority::SourceConstantValue;
    constants.validate()?;
    let mut runtime = Vec::new();
    for member in &ty.members {
        if let Member::Field(field) = member {
            let needs_store = match constants.field(ty, field)? {
                FieldConstantSelection::Owned(SourceConstantValue::Constant(_)) => false,
                FieldConstantSelection::Owned(SourceConstantValue::NotConstant) => true,
                FieldConstantSelection::UnownedCompatibility =>
                    !crate::item_assembly::static_final_field_has_associated_const(ty, field),
            };
            runtime.push(needs_store);
        }
    }
    let mut field_ordinal = 0;
    let mut steps = Vec::new();
    for index in 0..=ty.members.len() {
        for block in &ty.static_init_blocks {
            if block.member_index == index { steps.push(InitializationStep::Block(block)); }
        }
        if let Some(Member::Field(field)) = ty.members.get(index) {
            let needs_store = runtime[field_ordinal];
            field_ordinal += 1;
            if field.modifiers.contains(&Modifier::Static) && field.initializer.is_some()
                && needs_store && (!field.is_enum_constant()
                    || crate::constructor_plan::enum_requires_instance_initialization(ty))
            { steps.push(InitializationStep::Field(field)); }
        }
    }
    Ok(steps)
}

/// A settled pass-local layout. Field initializer expressions may change after
/// capture, but source member positions and declaration headers may not.
#[derive(Clone)]
pub(crate) struct InitializationLayout {
    owner_header: TypeDecl,
    slots: Vec<InitializationSlot>,
}
#[derive(Clone)]
enum InitializationSlot {
    Field { member_index: usize, declaration: FieldDecl },
    Block { source_ordinal: usize, member_index: usize },
}
impl InitializationLayout {
    pub(crate) fn capture_with_constants(
        ty: &TypeDecl, constants: &crate::source_constant_plan::SourceConstantViews<'_>,
    ) -> Result<Self, String> {
        Ok(Self::from_steps(ty, ordered_initializers_with_constants(ty, constants)?))
    }
    fn compatibility(ty: &TypeDecl) -> Self {
        Self::from_steps(ty, ordered_initializers(ty))
    }
    fn from_steps(ty: &TypeDecl, steps: Vec<InitializationStep<'_>>) -> Self {
        let slots = steps.into_iter().map(|step| match step {
            InitializationStep::Field(field) => {
                let member_index = ty.members.iter().position(|member|
                    matches!(member, Member::Field(candidate) if std::ptr::eq(candidate,field)))
                    .expect("current field step");
                let mut declaration = field.clone(); declaration.initializer = None;
                InitializationSlot::Field { member_index, declaration }
            }
            InitializationStep::Block(block) => InitializationSlot::Block {
                source_ordinal: ty.static_init_blocks.iter().position(|candidate|
                    std::ptr::eq(candidate,block)).expect("current block step"),
                member_index: block.member_index,
            },
        }).collect();
        Self { owner_header: FieldInitializerCopies::owner_header(ty), slots }
    }
    fn steps<'a>(&self, ty: &'a TypeDecl) -> Option<Vec<InitializationStep<'a>>> {
        if FieldInitializerCopies::owner_header(ty) != self.owner_header { return None; }
        self.slots.iter().map(|slot| match slot {
            InitializationSlot::Field { member_index, declaration } => {
                let Member::Field(field) = ty.members.get(*member_index)? else { return None; };
                let mut header=field.clone(); header.initializer=None;
                (header==*declaration).then_some(InitializationStep::Field(field))
            }
            InitializationSlot::Block { source_ordinal, member_index } => {
                let block=ty.static_init_blocks.get(*source_ordinal)?;
                (block.member_index==*member_index).then_some(InitializationStep::Block(block))
            }
        }).collect()
    }
}

/// Exact owner addresses for one immutable compiler phase. This catalog is
/// intentionally not transferable to a same-looking cloned program.
#[derive(Clone)]
pub(crate) struct InitializationLayoutCatalog {
    entries: Vec<(usize, InitializationLayout)>,
}
impl InitializationLayoutCatalog {
    pub(crate) fn capture(program: &Program,
        constants: &crate::source_constant_plan::SourceConstantViews<'_>,
    ) -> Result<Self, String> {
        struct Collector<'a,'b> {
            constants: &'a crate::source_constant_plan::SourceConstantViews<'b>,
            entries: Vec<(usize,InitializationLayout)>,
            error: Option<String>,
        }
        impl Collector<'_, '_> {
            fn block(&mut self,body:&Block) {
                crate::semantic_analysis::walk_block_stmts(body,&mut |stmt| {
                    if let Stmt::LocalType(ty)=stmt { self.owner(ty); }
                });
                crate::semantic_analysis::walk_block_exprs(body,&mut |value|self.expression(value));
            }
            fn expression(&mut self,value:&Expr) {
                match value {
                    Expr::New { body:Some(body),.. } => self.members(body),
                    Expr::Lambda { body:crate::java_ir::LambdaBody::Block(body),.. } => self.block(body),
                    _ => {}
                }
            }
            fn members(&mut self,values:&[Member]) {
                for member in values {
                    match member {
                        Member::Type(ty) => self.owner(ty),
                        Member::Method(method) => if let Some(body)=&method.body { self.block(body); },
                        Member::InstanceInitializer(init) => if let Some(body)=&init.frame.body { self.block(body); },
                        Member::Constructor(ctor) => if let Some(body)=&ctor.body { self.block(body); },
                        Member::Field(field) => if let Some(value)=&field.initializer {
                            crate::semantic_analysis::walk_expr(value,&mut |value|self.expression(value));
                        },
                        _ => {}
                    }
                }
            }
            fn owner(&mut self,ty:&TypeDecl) {
                let pointer=ty as *const TypeDecl as usize;
                if self.error.is_some() || self.entries.iter().any(|(current,_)|*current==pointer) { return; }
                match InitializationLayout::capture_with_constants(ty,self.constants) {
                    Ok(layout)=>self.entries.push((pointer,layout)),
                    Err(reason)=>{ self.error=Some(reason); return; }
                }
                self.members(&ty.members);
                for init in &ty.static_init_blocks { self.block(&init.block); }
            }
        }
        constants.validate()?;
        let mut collector=Collector { constants,entries:Vec::new(),error:None };
        for ty in &program.types { collector.owner(ty); }
        if let Some(reason)=collector.error { return Err(reason); }
        Ok(Self { entries:collector.entries })
    }
    pub(crate) fn for_type(&self, ty: &TypeDecl) -> Result<&InitializationLayout, String> {
        self.entries.iter().find(|(pointer,_)|*pointer==ty as *const TypeDecl as usize)
            .map(|(_,layout)|layout)
            .ok_or_else(||"class initializer layout does not name this exact current owner".into())
    }
}

pub(crate) fn requires_initialization_with_constants(ty:&TypeDecl,
    constants:&crate::source_constant_plan::SourceConstantViews<'_>,
) -> Result<bool,String> {
    let steps=ordered_initializers_with_constants(ty,constants)?;
    Ok(initializer(ty).is_some() || !steps.is_empty()
        || crate::constructor_plan::enum_requires_instance_initialization(ty))
}

pub(crate) fn reference_field_requires_prepared_null_with_constants(owner:&TypeDecl,field:&FieldDecl,
    constants:&crate::source_constant_plan::SourceConstantViews<'_>,
) -> Result<bool,String> {
    let is_constant=constants.java_constant_variable(owner,field)?;
    Ok(field.modifiers.contains(&Modifier::Static)
        && !matches!(crate::types::without_nullable(&field.ty),JavaType::Primitive(_)|JavaType::Void)
        && !is_constant)
}

pub(crate) fn initializer_statement_field_with_constants<'a>(ty:&'a TypeDecl,ordinal:usize,
    constants:&crate::source_constant_plan::SourceConstantViews<'_>,
) -> Result<Option<&'a FieldDecl>,String> {
    let steps=ordered_initializers_with_constants(ty,constants)?;
    let Some(InitializationStep::Field(field))=steps.get(ordinal) else { return Ok(None); };
    let Some(Stmt::Assign { target:Expr::Var(name,_),value })=
        initializer(ty).and_then(|method|method.body.as_ref()).and_then(|body|body.statements.get(ordinal))
        else { return Ok(None); };
    Ok((name==&field.name && field.initializer.as_ref()==Some(value)).then_some(*field))
}

/// Join only a current synthetic assignment to its exact original field. Graph
/// consumers can use the field's initializer key instead of minting a second
/// lexical lambda under `<clinit>`. No fake MethodDecl source lease is created.
pub(crate) fn initializer_statement_field(ty: &TypeDecl, ordinal: usize) -> Option<&FieldDecl> {
    let InitializationStep::Field(field) = *ordered_initializers(ty).get(ordinal)? else { return None; };
    let Stmt::Assign { target: Expr::Var(name, _), value } = initializer(ty)?.body.as_ref()?.statements.get(ordinal)? else { return None; };
    (name == &field.name && field.initializer.as_ref() == Some(value)).then_some(field)
}

/// A pass-local permission to refresh only genuine compiler-owned field copies.
/// Callers leave these copies untouched while transforming canonical fields;
/// refresh checks that promise before publishing the transformed expressions.
pub(crate) struct FieldInitializerCopies {
    owner_header: TypeDecl,
    header: MethodDecl,
    statement_count: usize,
    fields: Vec<(usize, FieldDecl, Expr)>,
    layout: InitializationLayout,
}
impl FieldInitializerCopies {
    fn owner_header(ty: &TypeDecl) -> TypeDecl {
        let mut header = ty.clone();
        header.members.clear();
        header.static_init_blocks.clear();
        header
    }
    fn unique_initializer(ty: &TypeDecl) -> bool {
        ty.members.iter().filter(|member| matches!(member,
            Member::Method(method) if is_initializer(method))).count() == 1
    }
    pub(crate) fn capture(ty: &TypeDecl) -> Option<Self> {
        Self::capture_from_layout(ty, InitializationLayout::compatibility(ty))
    }
    pub(crate) fn capture_from_layout(ty: &TypeDecl, layout: InitializationLayout) -> Option<Self> {
        if !Self::unique_initializer(ty) { return None; }
        let method = initializer(ty)?;
        if method.span != ty.span || method.original_type_context.is_some()
            || method.return_type != JavaType::Void || !method.params.is_empty()
            || !method.type_params.is_empty() || !method.type_param_bounds.is_empty()
            || !method.throws.is_empty()
            || method.modifiers != [Modifier::Private, Modifier::Static] { return None; }
        let body = method.body.as_ref()?;
        let steps = layout.steps(ty)?;
        if body.statements.len() != steps.len() { return None; }
        let mut fields = Vec::new();
        for (ordinal, step) in steps.into_iter().enumerate() {
            match step {
                InitializationStep::Field(field) => {
                    let Stmt::Assign { target: Expr::Var(name, _), value } = body.statements.get(ordinal)? else { return None; };
                    if name != &field.name || field.initializer.as_ref() != Some(value) { return None; }
                    let mut declaration = field.clone(); declaration.initializer = None;
                    fields.push((ordinal, declaration, field.initializer.clone()?));
                }
                InitializationStep::Block(_) => {
                    if !matches!(body.statements[ordinal], Stmt::Block(_)) { return None; }
                }
            }
        }
        let mut header = method.clone(); header.body = None;
        Some(Self { owner_header: Self::owner_header(ty), header, statement_count: body.statements.len(), fields, layout })
    }
    pub(crate) fn contains(&self, ordinal: usize) -> bool {
        self.fields.iter().any(|(index, _, _)| *index == ordinal)
    }
    pub(crate) fn refresh(self, ty: &mut TypeDecl) -> bool {
        if Self::owner_header(ty) != self.owner_header || !Self::unique_initializer(ty) { return false; }
        let Some(method) = initializer(ty) else { return false; };
        let mut header = method.clone(); header.body = None;
        let Some(body) = method.body.as_ref() else { return false; };
        if header != self.header || body.statements.len() != self.statement_count { return false; }
        let Some(steps) = self.layout.steps(ty) else { return false; };
        if steps.len() != self.statement_count { return false; }
        let mut replacements = Vec::new();
        for (ordinal, declaration, copied) in self.fields {
            let Some(InitializationStep::Field(field)) = steps.get(ordinal) else { return false; };
            let mut current = (**field).clone(); current.initializer = None;
            if current != declaration { return false; }
            let Some(Stmt::Assign { target: Expr::Var(name, _), value }) = body.statements.get(ordinal) else { return false; };
            if name != &field.name || value != &copied { return false; }
            let Some(value) = field.initializer.clone() else { return false; };
            replacements.push((ordinal, value));
        }
        let method = ty.members.iter_mut().find_map(|member| match member {
            Member::Method(method) if is_initializer(method) => Some(method), _ => None,
        }).expect("validated initializer");
        for (ordinal, value) in replacements {
            let Stmt::Assign { value: target, .. } = &mut method.body.as_mut().unwrap().statements[ordinal] else { unreachable!() };
            *target = value;
        }
        true
    }
}

/// Pass-local inverse transport for original static block endpoints. The
/// executed synthetic blocks remain the sole binding/resolution producers.
/// Capturing this lease does not grant execution or accept a detached clone.
pub(crate) struct StaticInitializerCopies {
    owner_address: usize,
    owner_header: TypeDecl,
    header: MethodDecl,
    statement_address: usize,
    statement_count: usize,
    layout: Vec<StaticCopyStep>,
    settled: InitializationLayout,
}
enum StaticCopyStep {
    Field(FieldDecl),
    Block {
        source_ordinal: usize,
        original: StaticInitBlock,
        statement_address: usize,
        statement_count: usize,
    },
}
impl StaticInitializerCopies {
    pub(crate) fn capture(ty: &TypeDecl) -> Option<Self> {
        Self::capture_from_layout(ty, InitializationLayout::compatibility(ty))
    }
    pub(crate) fn capture_from_layout(ty: &TypeDecl, settled: InitializationLayout) -> Option<Self> {
        if ty.static_init_blocks.is_empty() {
            return None;
        }
        let fields = FieldInitializerCopies::capture_from_layout(ty, settled.clone())?;
        let body = initializer(ty)?.body.as_ref()?;
        let mut layout = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (ordinal, step) in settled.steps(ty)?.into_iter().enumerate() {
            match step {
                InitializationStep::Field(field) => {
                    let mut declaration = field.clone();
                    declaration.initializer = None;
                    layout.push(StaticCopyStep::Field(declaration));
                }
                InitializationStep::Block(block) => {
                    let source_ordinal = ty
                        .static_init_blocks
                        .iter()
                        .position(|candidate| std::ptr::eq(candidate, block))?;
                    if !seen.insert(source_ordinal) {
                        return None;
                    }
                    let Stmt::Block(copy) = body.statements.get(ordinal)? else {
                        return None;
                    };
                    if copy != &block.block {
                        return None;
                    }
                    layout.push(StaticCopyStep::Block {
                        source_ordinal,
                        original: block.clone(),
                        statement_address: copy.statements.as_ptr() as usize,
                        statement_count: copy.statements.len(),
                    });
                }
            }
        }
        if seen.len() != ty.static_init_blocks.len() {
            return None;
        }
        Some(Self {
            owner_address: ty as *const TypeDecl as usize,
            owner_header: fields.owner_header,
            header: fields.header,
            statement_address: body.statements.as_ptr() as usize,
            statement_count: body.statements.len(),
            layout,
            settled,
        })
    }
    pub(crate) fn refresh(self, ty: &mut TypeDecl) -> bool {
        if ty as *const TypeDecl as usize != self.owner_address
            || FieldInitializerCopies::owner_header(ty) != self.owner_header
            || !FieldInitializerCopies::unique_initializer(ty)
        {
            return false;
        }
        let Some(method) = initializer(ty) else {
            return false;
        };
        let mut header = method.clone();
        header.body = None;
        let Some(body) = &method.body else {
            return false;
        };
        if header != self.header
            || body.statements.len() != self.statement_count
            || body.statements.as_ptr() as usize != self.statement_address
        {
            return false;
        }
        let Some(steps) = self.settled.steps(ty) else { return false; };
        if steps.len() != self.layout.len() {
            return false;
        }
        let mut replacements = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (ordinal, (saved, step)) in self.layout.into_iter().zip(steps).enumerate() {
            match (saved, step) {
                (StaticCopyStep::Field(expected), InitializationStep::Field(field)) => {
                    let mut current = field.clone();
                    current.initializer = None;
                    if current != expected {
                        return false;
                    }
                }
                (
                    StaticCopyStep::Block {
                        source_ordinal,
                        original,
                        statement_address,
                        statement_count,
                    },
                    InitializationStep::Block(block),
                ) => {
                    if !seen.insert(source_ordinal)
                        || ty.static_init_blocks.get(source_ordinal) != Some(&original)
                        || !std::ptr::eq(&ty.static_init_blocks[source_ordinal], block)
                    {
                        return false;
                    }
                    let Some(Stmt::Block(copy)) = body.statements.get(ordinal) else {
                        return false;
                    };
                    // Both known resolver passes mutate statements in place. A
                    // swapped, cloned or replaced nonempty synthetic block loses
                    // this lease even if its source-looking content is identical.
                    // Empty blocks carry no transformed state to transfer.
                    if copy.statements.as_ptr() as usize != statement_address
                        || copy.statements.len() != statement_count
                    {
                        return false;
                    }
                    replacements.push((source_ordinal, copy.clone()));
                }
                _ => return false,
            }
        }
        if seen.len() != ty.static_init_blocks.len() {
            return false;
        }
        // Validate every endpoint before publishing any inverse copy.
        for (ordinal, block) in replacements {
            ty.static_init_blocks[ordinal].block = block;
        }
        true
    }
}

/// Plan every original owner before changing any AST. A failed owned frame or
/// field join leaves the entire program untouched. The transport wrapper owns
/// continuation publication after this specific append-only producer.
pub(crate) fn materialize_with_census(
    program: &mut Program,
    census: Option<&crate::original_java_authority::VerifiedSourceConstantCensus>,
) -> Result<(), String> {
    fn plan(ty: &TypeDecl, path: &mut Vec<usize>,
        constants: &crate::source_constant_plan::SourceConstantViews<'_>,
        commands: &mut Vec<(Vec<usize>, Vec<Stmt>)>,
    ) -> Result<(), String> {
        let layout = InitializationLayout::capture_with_constants(ty, constants)?;
        let steps = layout.steps(ty).ok_or("class initializer layout lost current owner")?;
        if initializer(ty).is_none() && (!steps.is_empty()
            || crate::constructor_plan::enum_requires_instance_initialization(ty)) {
            let statements = steps.into_iter().map(|step| match step {
                InitializationStep::Block(block) => Stmt::Block(block.block.clone()),
                InitializationStep::Field(field) => Stmt::Assign {
                    target: Expr::Var(field.name.clone(), Default::default()),
                    value: field.initializer.clone().expect("selected initializer"),
                },
            }).collect();
            commands.push((path.clone(), statements));
        }
        for (index, member) in ty.members.iter().enumerate() {
            if let Member::Type(nested) = member {
                path.push(index); plan(nested,path,constants,commands)?; path.pop();
            }
        }
        Ok(())
    }
    let commands = {
        let constants=crate::source_constant_plan::SourceConstantViews::from_census(census,&[program]);
        constants.validate()?;
        let mut commands=Vec::new();
        for (index,ty) in program.types.iter().enumerate() {
            plan(ty,&mut vec![index],&constants,&mut commands)?;
        }
        commands
    };
    for (path,statements) in commands {
        let mut ty=&mut program.types[path[0]];
        for index in &path[1..] {
            let Member::Type(nested)=&mut ty.members[*index] else { unreachable!("planned nested owner") };
            ty=nested;
        }
        append_initializer(ty,statements);
    }
    Ok(())
}

pub(crate) fn materialize(program: &mut Program) {
    for ty in &mut program.types {
        materialize_type(ty);
    }
}

fn materialize_type(ty: &mut TypeDecl) {
    for member in &mut ty.members {
        if let Member::Type(nested) = member {
            materialize_type(nested);
        }
    }
    if !requires_initialization(ty) || initializer(ty).is_some() {
        return;
    }
    let mut statements = Vec::new();
    // Keep each block's lexical scope while interleaving field writes in the
    // original Java order. Existing associated scalar constants need no store.
    for step in ordered_initializers(ty) {
        statements.push(match step {
            InitializationStep::Block(block) => Stmt::Block(block.block.clone()),
            InitializationStep::Field(field) => Stmt::Assign {
                target: Expr::Var(field.name.clone(), Default::default()),
                value: field.initializer.as_ref().expect("selected initializer").clone(),
            },
        });
    }
    append_initializer(ty, statements);
}

fn append_initializer(ty: &mut TypeDecl, statements: Vec<Stmt>) {
    ty.members.push(Member::Method(MethodDecl {
            original_type_context: None,
        name: INITIALIZER_NAME.into(),
        rust_name: Some("__java_class_init_body".into()),
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        return_type: JavaType::Void,
        throws: Vec::new(),
        params: Vec::new(),
        modifiers: vec![Modifier::Private, Modifier::Static],
        body: Some(Block { statements }),
        span: ty.span,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_map_initializer_checks_the_exact_default_owner_chain() {
        use crate::facts::{ExternalCrateTypeMappingFact, FactProvenance};
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let map = native_external_interface_descriptor_with_facts("java.util.Map", &facts).unwrap();
        assert!(map.declares_default_methods && map.superinterfaces.is_empty());
        for owner in ["java.util.Map", "java.util.AbstractMap", "java.util.HashMap", "java.util.LinkedHashMap"] {
            assert!(native_prerequisite_has_empty_initializer_with_facts(owner, &facts), "{owner}");
            assert!(!native_prerequisite_is_ready(owner));
        }
        assert!(!native_prerequisite_has_empty_initializer_with_facts("other.HashMap", &facts));
        for dependency in ["java.util.Map", "java.util.AbstractMap", "java.util.HashMap", "java.util.LinkedHashMap"] {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                type_name: dependency.into(),
                rust_type_name: "CustomMap".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
            assert!(!native_prerequisite_has_empty_initializer_with_facts("java.util.LinkedHashMap", &changed), "{dependency}");
        }
    }

    #[test]
    fn native_icne_empty_initializer_is_facts_aware_and_not_startup_readiness() {
        use crate::facts::FactProvenance;
        let owner = "java.nio.charset.IllegalCharsetNameException";
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        assert!(native_prerequisite_has_empty_initializer_with_facts(owner, &facts));
        assert!(!native_prerequisite_is_ready(owner));
        assert!(!native_prerequisite_has_empty_initializer(owner));
        for unproved in ["IllegalCharsetNameException", "foreign.IllegalCharsetNameException",
            "java.nio.charset.UnsupportedCharsetException", "java.nio.charset.Charset"]
        {
            assert!(!native_prerequisite_has_empty_initializer_with_facts(unproved, &facts),
                "no spelling/superclass rule for {unproved}");
        }
        for dependency in [owner, "java.lang.IllegalArgumentException", "java.lang.RuntimeException",
            "java.lang.Exception", "java.lang.Throwable"]
        {
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: dependency.into(), rust_type_name: "JavaException".into(),
                reference_identity_method: None, provenance: FactProvenance::UserOverride,
            });
            assert!(!native_prerequisite_has_empty_initializer_with_facts(owner, &changed),
                "replaced chain dependency {dependency}");
        }
    }

    #[test]
    fn settled_copy_layout_survives_runtime_initializer_becoming_rust_const_syntax() {
        let mut program = crate::parser::parse_java_source(
            "class Init { static final int value = first(); static { sink(1); } static int first(){return 1;} static void sink(int x){} }",
        ).program;
        materialize(&mut program);
        let ty = &mut program.types[0];
        let fields = FieldInitializerCopies::capture(ty).unwrap();
        let blocks = StaticInitializerCopies::capture(ty).unwrap();
        let replacement = crate::parser::parse_java_source(
            "class Replacement { static final int value = 7; static { sink(9); } }",
        ).program;
        let Member::Field(replacement_field) = &replacement.types[0].members[0] else { panic!() };
        let Member::Field(field) = &mut ty.members[0] else { panic!() };
        field.initializer = replacement_field.initializer.clone();
        // Rewrite the executed block in place, retaining its exact endpoint.
        let method = ty.members.iter_mut().find_map(|member| match member {
            Member::Method(method) if is_initializer(method) => Some(method), _ => None,
        }).unwrap();
        let Stmt::Block(block) = &mut method.body.as_mut().unwrap().statements[1] else { panic!() };
        block.statements[0] = replacement.types[0].static_init_blocks[0].block.statements[0].clone();
        assert!(fields.refresh(ty));
        assert!(blocks.refresh(ty));
        let Member::Field(field) = &ty.members[0] else { panic!() };
        let Stmt::Assign { value, .. } = &initializer(ty).unwrap().body.as_ref().unwrap().statements[0] else { panic!() };
        assert_eq!(field.initializer.as_ref(), Some(value));
        assert_eq!(ty.static_init_blocks[0].block, replacement.types[0].static_init_blocks[0].block);
    }

    #[test]
    fn settled_copy_layout_rejects_replaced_field_declaration_without_partial_refresh() {
        let mut program=crate::parser::parse_java_source(
            "class Init { static final int value = first(); static int first(){return 1;} }",
        ).program;
        materialize(&mut program);
        let ty=&mut program.types[0];
        let fields=FieldInitializerCopies::capture(ty).unwrap();
        let Member::Field(field)=&mut ty.members[0] else { panic!() };
        field.name="replacement".into();
        let before=ty.clone();
        assert!(!fields.refresh(ty));
        assert_eq!(*ty,before);
    }

    #[test]
    fn layout_catalog_includes_nested_and_local_types_and_rejects_clones() {
        let program=crate::parser::parse_java_source(
            "class Outer { class Nested {} void method(){ class Local {} } }",
        ).program;
        let constants=crate::source_constant_plan::SourceConstantViews::from_census(None,&[&program]);
        let catalog=InitializationLayoutCatalog::capture(&program,&constants).unwrap();
        let outer=&program.types[0];
        let nested=outer.members.iter().find_map(|member|match member {
            Member::Type(ty)=>Some(ty),_=>None,
        }).unwrap();
        assert!(catalog.for_type(outer).is_ok());
        assert!(catalog.for_type(nested).is_ok());
        assert!(catalog.for_type(&outer.clone()).is_err());
        let method=outer.members.iter().find_map(|member|match member {
            Member::Method(method) if method.name=="method"=>Some(method),_=>None,
        }).unwrap();
        let Stmt::LocalType(local)=&method.body.as_ref().unwrap().statements[0] else { panic!() };
        assert!(catalog.for_type(local).is_ok());
    }

    #[test]
    fn same_typed_enum_aliases_remain_ordinary_ordered_static_fields() {
        let mut program = crate::parser::parse_java_source(
            "enum E { FIRST; static final E ALIAS = FIRST; static E chosen = FIRST; static { chosen = ALIAS; } }",
        ).program;
        materialize(&mut program);
        let body = initializer(&program.types[0])
            .unwrap()
            .body
            .as_ref()
            .unwrap();
        assert_eq!(body.statements.len(), 3);
        assert!(
            matches!(&body.statements[0], Stmt::Assign { target: Expr::Var(name, _), .. } if name == "ALIAS")
        );
        assert!(
            matches!(&body.statements[1], Stmt::Assign { target: Expr::Var(name, _), .. } if name == "chosen")
        );
        assert!(matches!(&body.statements[2], Stmt::Block(_)));
    }

    #[test]
    fn initializer_is_ordered_scoped_and_idempotent() {
        let mut program = crate::parser::parse_java_source(
            "class Init { static int a = first(); static { int x = a; } static int b = second(); static { int x = b; } static int first() { return 1; } static int second() { return 2; } }",
        ).program;
        materialize(&mut program);
        let first = program.clone();
        materialize(&mut program);
        assert_eq!(program, first);
        let body = initializer(&program.types[0])
            .unwrap()
            .body
            .as_ref()
            .unwrap();
        assert_eq!(body.statements.len(), 4);
        assert!(
            matches!(&body.statements[0], Stmt::Assign { target: Expr::Var(name, _), .. } if name == "a")
        );
        assert!(matches!(&body.statements[1], Stmt::Block(_)));
        assert!(
            matches!(&body.statements[2], Stmt::Assign { target: Expr::Var(name, _), .. } if name == "b")
        );
        assert!(matches!(&body.statements[3], Stmt::Block(_)));
    }
}

#[cfg(test)]
#[path = "class_initialization_constant_tests.rs"]
mod constant_tests;
