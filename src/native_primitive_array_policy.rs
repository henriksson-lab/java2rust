//! One native header ABI for primitive array classes exposed through Object.
//! This selects a representation, not a value-flow or native-factory receipt.
//! Raw factory Vec payloads still need their own fresh-allocation completion.
use std::collections::{BTreeSet, HashMap};

use crate::effective_facts::EffectiveFacts;
use crate::facts::FactSet;
use crate::java_ir::{BinaryOp, Block, Expr, JavaType, LambdaBody, Member, Param, PrimitiveType, Program, ResolvedConstructor, Stmt, TypeDecl};
use crate::storage_strategy::StoragePlacement;
use crate::types::{TypeEnv, infer_expr_type};
use crate::usage::UsageFacts;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NativePrimitiveArrayPolicy {
    descriptors: BTreeSet<&'static str>,
}

struct SelectionContext<'a> {
    facts: EffectiveFacts<'a>,
    program: &'a Program,
    sources: std::cell::OnceCell<crate::resolve::SourceSymbols>,
}

impl<'a> std::ops::Deref for SelectionContext<'a> {
    type Target = EffectiveFacts<'a>;
    fn deref(&self) -> &Self::Target { &self.facts }
}

/// Synthetic Java nullability does not change the array class. Genuine
/// Optional, reference arrays and higher ranks are different types entirely.
pub(crate) fn descriptor(ty: &JavaType) -> Option<&'static str> {
    let JavaType::Array(element) = crate::types::without_nullable(ty) else { return None; };
    Some(match element.as_ref() {
        JavaType::Primitive(PrimitiveType::Boolean) => "[Z",
        JavaType::Primitive(PrimitiveType::Byte) => "[B",
        JavaType::Primitive(PrimitiveType::Short) => "[S",
        JavaType::Primitive(PrimitiveType::Char) => "[C",
        JavaType::Primitive(PrimitiveType::Int) => "[I",
        JavaType::Primitive(PrimitiveType::Long) => "[J",
        JavaType::Primitive(PrimitiveType::Float) => "[F",
        JavaType::Primitive(PrimitiveType::Double) => "[D",
        _ => return None,
    })
}

impl NativePrimitiveArrayPolicy {
    pub(crate) fn descriptors(&self) -> impl Iterator<Item = &str> {
        self.descriptors.iter().copied()
    }

    pub(crate) fn contains_descriptor(&self, descriptor: &str) -> bool {
        self.descriptors.contains(descriptor)
    }

    pub(crate) fn allocation(&self, ty: &JavaType) -> Option<StoragePlacement> {
        self.contains_descriptor(descriptor(ty)?).then(|| StoragePlacement::new(true, true, true))
    }

    pub(crate) fn collect(program: &Program, usage: &UsageFacts, facts: &FactSet) -> Self {
        // Parsed SOURCE declarations win even for callers of the legacy raw
        // representation API which have not yet merged declaration facts.
        let mut current_facts = facts.clone();
        current_facts.extend_from(crate::resolve::declaration_facts_from_program(program));
        let effective = SelectionContext {
            facts: EffectiveFacts::new(&current_facts),
            program,
            sources: std::cell::OnceCell::new(),
        };
        let mut policy = Self::default();
        for body in usage.method_entries().map(|(_, body)| body)
            .chain(usage.constructor_entries().map(|(_, body)| body))
        {
            policy.usage_erasure(body, &effective);
        }
        for (_, body) in usage.field_initializer_entries() {
            policy.usage_erasure(body, &effective);
        }
        // Exact primitive syntax cannot be stolen by a source class alias.
        // A serialized external fact never adds a descriptor to this set.
        crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
            if let Expr::Cast { ty, origin, .. } = expr
                && origin.source_span().is_some()
                && let Some(descriptor) = descriptor(ty)
            {
                policy.descriptors.insert(descriptor);
            }
        });
        for ty in &program.types { policy.type_erasure(ty, &effective); }
        policy
    }

    pub(crate) fn select_type(&mut self, ty: &JavaType) {
        if let Some(descriptor) = descriptor(ty) { self.descriptors.insert(descriptor); }
    }

    fn usage_erasure(&mut self, body: &crate::usage::MethodUsageFacts, facts: &EffectiveFacts<'_>) {
        for (source, target) in body.nullable_collection_storage_flows()
            .iter().chain(body.native_collection_reference_transfers())
            .chain(body.native_collection_storage_flows())
        {
            if facts.native_erased_object_carrier(&target.ty) { self.select_type(&source.ty); }
        }
        for (source, target, _, _) in body.native_retained_input_domains() {
            if facts.native_erased_object_carrier(&target.ty) { self.select_type(&source.ty); }
        }
    }

    fn erasure(&mut self, expr: &Expr, target: &JavaType, env: &TypeEnv, facts: &SelectionContext<'_>) {
        if facts.native_erased_object_carrier(target) {
            match expr {
                // A reference conditional may have Object as its Java LUB.
                // Each original value arm still has its own array birth.
                Expr::Ternary { then_expr, else_expr, .. } => {
                    self.erasure(then_expr, target, env, facts);
                    self.erasure(else_expr, target, env, facts);
                }
                Expr::Switch { cases, .. } => {
                    for case in cases { self.erasure(&case.value, target, env, facts); }
                }
                _ => self.select_type(&infer_expr_type(expr, env)),
            }
        }
        if let Expr::Lambda { body, .. } = expr
            && let JavaType::Named { args, .. } = crate::types::without_nullable(target)
        {
            let result = if let Some(functional) = facts.native_functional_carrier(target) {
                let raw = vec![crate::parser::parse_type("java.lang.Object"); 2];
                functional.return_type(if args.is_empty() { &raw } else { args })
            } else if facts.has_parsed_source_definition(target) {
                facts.sources.get_or_init(|| crate::resolve::source_symbols_from_program(facts.program))
                    .source_functional_interface_call(target).map(|call| call.return_type)
            } else { None };
            if let Some(result) = result {
                match body {
                    LambdaBody::Expr(value) => self.erasure(value, &result, env, facts),
                    LambdaBody::Block(block) => self.body_erasure(block, Some(&result), env, facts),
                }
            }
        }
    }

    fn expression_erasure(&mut self, expr: &Expr, env: &TypeEnv, facts: &SelectionContext<'_>) {
        match expr {
            Expr::Cast { ty, expr, .. } => self.erasure(expr, ty, env, facts),
            Expr::Binary { op: BinaryOp::Assign, left, right } => {
                self.erasure(right, &infer_expr_type(left, env), env, facts);
            }
            Expr::Call { args, resolved: Some(call), .. } if call.invocation_is_consistent() => {
                for (index, arg) in args.iter().enumerate() {
                    if let Some(target) = crate::call_plan::resolved_call_arg_target_type(call, index) {
                        self.erasure(arg, target, env, facts);
                    }
                }
            }
            Expr::New { args, resolved: Some(call), .. } if call.invocation_is_consistent() => {
                for (index, arg) in args.iter().enumerate() {
                    if let Some(target) = constructor_argument_target(call, index) {
                        self.erasure(arg, target, env, facts);
                    }
                }
            }
            _ => {}
        }
    }

    fn body_erasure(&mut self, body: &Block, result: Option<&JavaType>, env: &TypeEnv, facts: &SelectionContext<'_>) {
        // Usage already records named aliases. These additional contexts
        // account for fresh values with no binding/storage origin of their own.
        // Pair them with the existing lexical walker, so a field with the same
        // spelling as a local cannot select the wrong array class.
        enum Destination { Declared(JavaType), Assignment(Expr) }
        let mut destinations = HashMap::<usize, Vec<Destination>>::new();
        let mut add = |value: &Expr, destination| {
            destinations.entry(std::ptr::from_ref(value) as usize).or_default().push(destination);
        };
        crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| match stmt {
            Stmt::VarDecl { ty, initializer: Some(value), .. } => add(value, Destination::Declared(ty.clone())),
            Stmt::Return(Some(value)) => {
                if let Some(result) = result { add(value, Destination::Declared(result.clone())); }
            }
            Stmt::Assign { target, value } => add(value, Destination::Assignment(target.clone())),
            Stmt::ConstructorInvocation { args, resolved: Some(call), .. } if call.invocation_is_consistent() => {
                for (index, arg) in args.iter().enumerate() {
                    if let Some(target) = constructor_argument_target(call, index) {
                        add(arg, Destination::Declared(target.clone()));
                    }
                }
            }
            _ => {}
        });
        crate::semantic_analysis::walk_block_exprs_with_types(body, env, &mut |expr, env| {
            self.expression_erasure(expr, env, facts);
            for destination in destinations.get(&(std::ptr::from_ref(expr) as usize)).into_iter().flatten() {
                match destination {
                    Destination::Declared(target) => self.erasure(expr, target, env, facts),
                    Destination::Assignment(target) => self.erasure(expr, &infer_expr_type(target, env), env, facts),
                }
            }
        });
    }

    fn type_erasure(&mut self, ty: &TypeDecl, facts: &SelectionContext<'_>) {
        let mut env = TypeEnv::new();
        env.bind_this_type(ty);
        for member in &ty.members {
            if let Member::Field(field) = member { env.insert_field(field.name.clone(), field.ty.clone()); }
        }
        for member in &ty.members {
            match member {
                Member::Field(field) => if let Some(value) = &field.initializer {
                    self.erasure(value, &field.ty, &env, facts);
                    crate::semantic_analysis::walk_expr(value, &mut |expr| self.expression_erasure(expr, &env, facts));
                },
                Member::Method(method) => if let Some(body) = &method.body {
                    let mut env = env.clone();
                    install_params(&mut env, &method.params);
                    self.body_erasure(body, Some(&method.return_type), &env, facts);
                },
                Member::InstanceInitializer(initializer) => {
                    self.body_erasure(initializer.body(), None, &env, facts);
                }
                Member::Constructor(ctor) => if let Some(body) = &ctor.body {
                    let mut env = env.clone();
                    install_params(&mut env, &ctor.params);
                    self.body_erasure(body, None, &env, facts);
                },
                Member::Type(nested) => self.type_erasure(nested, facts),
                _ => {}
            }
        }
        for block in &ty.static_init_blocks { self.body_erasure(&block.block, None, &env, facts); }
    }
}

fn constructor_argument_target(call: &ResolvedConstructor, index: usize) -> Option<&JavaType> {
    if let Some(invocation) = &call.invocation { return invocation.argument_targets.get(index); }
    call.arg_coercions.iter().find(|coercion| coercion.arg_index == index)
        .map(|coercion| &coercion.target)
        .or_else(|| call.params.get(index).map(|param| &param.ty))
}

fn install_params(env: &mut TypeEnv, params: &[Param]) {
    let names = params.iter().map(|param| param.source_name.as_str()).collect::<BTreeSet<_>>();
    for param in params { env.insert_local(param.source_name.clone(), param.ty.clone()); }
    for param in params {
        if !names.contains(param.name.as_str()) && env.local_type(&param.name).is_none()
            && env.field_type_exact(&param.name).is_none()
            && params.iter().filter(|other| other.name == param.name).count() == 1
        {
            env.insert_local(param.name.clone(), param.ty.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::representation::RepresentationPlan;

    fn plan(source: &str) -> RepresentationPlan {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        crate::representation::plan_representations(&resolved.program, &resolved.facts)
    }

    fn selected(plan: &RepresentationPlan) -> Vec<&str> {
        plan.canonical_native_primitive_array_policy().descriptors().collect()
    }

    #[test]
    fn actual_primitive_casts_select_exact_classes_without_unrelated_arrays() {
        let plan = plan("class Host {byte[] bytes(Object value){return (byte[])value;} char[] chars(Object value){return (char[])value;} long[] untouched(long[] value){return value;}}");
        assert_eq!(selected(&plan), ["[B", "[C"]);
        for ty in ["byte[]", "char[]"] {
            assert_eq!(plan.canonical_native_primitive_array_allocation(&crate::parser::parse_type(ty)),
                       Some(StoragePlacement::new(true, true, true)));
        }
        assert!(plan.canonical_native_primitive_array_allocation(&crate::parser::parse_type("long[]")).is_none());
    }

    #[test]
    fn inline_erasure_births_fields_returns_locals_and_actual_call_arguments_select_policy() {
        let plan = plan("class Host {Object field=new byte[]{1}; static Object pass(Object value){return value;} Object chars(){return new char[]{'a'};} Object ints(){return pass(new int[]{3});} Object local(){Object value=new short[1];return value;}}");
        assert_eq!(selected(&plan), ["[B", "[C", "[I", "[S"]);
    }

    #[test]
    fn aliases_and_shadowed_local_types_select_actual_array_class() {
        let plan = plan("class Host {byte[] values; Object run(){int[] values=new int[1];Object erased=values;return erased;} Object other(){char[] chars=new char[1];return chars;}}");
        assert_eq!(selected(&plan), ["[C", "[I"]);
    }

    #[test]
    fn conditional_fresh_values_and_native_object_suppliers_keep_erasure_context() {
        let plan = plan("import java.util.function.Supplier; class Host {Object values(boolean condition){return condition?new float[1]:new Object();} Supplier<Object> provider=()->new double[1];}");
        assert_eq!(selected(&plan), ["[D", "[F"]);
    }

    #[test]
    fn actual_source_callback_descriptor_selects_erased_array_result_only() {
        let plan = plan("interface Erased {Object get();} interface Typed {long[] get();} class Host {Erased erased=()->new int[1]; Typed typed=()->new long[1];}");
        assert_eq!(selected(&plan), ["[I"]);
    }

    #[test]
    fn descriptor_boundary_accepts_all_eight_primitive_classes_and_only_outer_nullable() {
        let mut policy = NativePrimitiveArrayPolicy::default();
        for (ty, expected) in [("boolean[]", "[Z"), ("byte[]", "[B"), ("short[]", "[S"),
                               ("char[]", "[C"), ("int[]", "[I"), ("long[]", "[J"),
                               ("float[]", "[F"), ("double[]", "[D")] {
            let ty = crate::parser::parse_type(ty);
            assert_eq!(descriptor(&ty), Some(expected));
            policy.select_type(&ty);
            assert_eq!(policy.allocation(&crate::types::nullable_java_type(ty)), Some(StoragePlacement::new(true, true, true)));
        }
        for name in ["byte[][]", "Object[]", "String[]", "T", "T[]", "java.util.Optional<byte[]>"] {
            let ty = crate::parser::parse_type(name);
            assert!(descriptor(&ty).is_none(), "{name}");
            assert!(policy.allocation(&ty).is_none(), "{name}");
        }
        let malformed = JavaType::Array(Box::new(crate::types::nullable_java_type(JavaType::Primitive(PrimitiveType::Byte))));
        assert!(descriptor(&malformed).is_none());
        assert!(policy.allocation(&crate::parser::parse_type("java.lang.Object")).is_none());
    }

    #[test]
    fn source_object_shadow_and_declaration_only_arrays_do_not_mint_native_erasure() {
        let source = "class Object {} class Host {Object value(){return (Object)new byte[1];} long[] plain(){return new long[1];}}";
        // This negative admission probe need not be a valid Java cast: spelling
        // a source Object must never authorize the native Object path.
        let parsed = crate::parser::parse_java_source(source);
        let facts = FactSet::default();
        let shadow_plan = crate::representation::plan_representations(&parsed.program, &facts);
        assert!(selected(&shadow_plan).is_empty());
        assert!(selected(&plan("class Host {byte[] value(){return new byte[1];}}")).is_empty());
    }

    #[test]
    fn selected_native_descriptor_cannot_select_jvm_reference_layout() {
        let source = "class Host {byte[] value(Object input){return (byte[])input;}}";
        let native = plan(source);
        let raw = crate::parser::parse_java_source(source);
        let world = crate::execution_world::WorldPlan::for_raw_units(
            crate::execution_world::ExecutionWorld::Jvm, &[(&raw.program, source)]).unwrap();
        let jvm = native.with_world_plan(world);
        assert!(!jvm.canonical_native_primitive_array_descriptor("[B"));
        assert!(jvm.canonical_native_primitive_array_allocation(&crate::parser::parse_type("byte[]")).is_none());
        let native = jvm.with_world_plan(Default::default());
        assert!(native.canonical_native_primitive_array_descriptor("[B"));
    }
}
