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
    owner == "java.util.function.Function" && native_function_initialization_backend(owner, facts)
        || native_spliterator_initialization_backend(owner, facts)
        || native_prerequisite_has_empty_initializer(owner)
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
        if !Self::unique_initializer(ty) { return None; }
        let method = initializer(ty)?;
        if method.span != ty.span || method.original_type_context.is_some()
            || method.return_type != JavaType::Void || !method.params.is_empty()
            || !method.type_params.is_empty() || !method.type_param_bounds.is_empty()
            || !method.throws.is_empty()
            || method.modifiers != [Modifier::Private, Modifier::Static] { return None; }
        let body = method.body.as_ref()?;
        let steps = ordered_initializers(ty);
        if body.statements.len() != steps.len() { return None; }
        let mut fields = Vec::new();
        for (ordinal, step) in steps.into_iter().enumerate() {
            match step {
                InitializationStep::Field(_) => {
                    let field = initializer_statement_field(ty, ordinal)?;
                    let mut declaration = field.clone(); declaration.initializer = None;
                    fields.push((ordinal, declaration, field.initializer.clone()?));
                }
                InitializationStep::Block(_) => {
                    if !matches!(body.statements[ordinal], Stmt::Block(_)) { return None; }
                }
            }
        }
        let mut header = method.clone(); header.body = None;
        Some(Self { owner_header: Self::owner_header(ty), header, statement_count: body.statements.len(), fields })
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
        let steps = ordered_initializers(ty);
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
        if ty.static_init_blocks.is_empty() {
            return None;
        }
        let fields = FieldInitializerCopies::capture(ty)?;
        let body = initializer(ty)?.body.as_ref()?;
        let mut layout = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (ordinal, step) in ordered_initializers(ty).into_iter().enumerate() {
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
        let steps = ordered_initializers(ty);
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
