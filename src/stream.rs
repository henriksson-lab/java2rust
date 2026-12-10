#[cfg(test)]
#[path = "stream_source_factory_tests.rs"]
mod source_factory_boundary_contracts;

#[cfg(test)]
#[path = "stream_collection_birth_tests.rs"]
mod collection_birth_boundary_contracts;

#[cfg(test)]
#[path = "stream_numeric_nominal_tests.rs"]
pub(crate) mod numeric_nominal_contracts;

use crate::conversion_plan::LoweredType;
use crate::conversion_plan::effective_stream_item_shape;
use crate::expr_shape::{ExprShapeContext, ShapeEnv, infer_expr_shape_with_context};
use crate::facts::FactSet;
use crate::java_ir::{Block, Expr, JavaType, LambdaBody, PrimitiveType, Stmt};
use crate::method_reference_shape::infer_single_input_method_reference_output_shape_with_context;
use crate::shape_projection::iteration_element_shape;
use crate::slot_shape::RustSlotShape;
use crate::stdlib::JavaCollectionKind;
use crate::stream_shape::{
    infer_stream_lambda_body_shape_with_facts, infer_stream_source_element_shape_with_facts,
};
use crate::types::{TypeEnv, optional_java_type, sequence_element_type};

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckedCollectorIntegerValue<'a> {
    Boxed,
    Primitive,
    SourcePrimitive {
        owner: &'a crate::java_ir::TypeDecl,
        method: &'a crate::java_ir::MethodDecl,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckedIntegerCollector<'a> {
    String(CheckedCollectorIntegerValue<'a>),
    Object(CheckedCollectorIntegerValue<'a>),
}

fn selected_source_collector_integer_mapper<'a>(
    expr: &Expr,
    emitting: &crate::original_java_authority::OriginalExecutableContext,
    scope: &crate::original_string_type_binding::PreparedConstructorBodyScope<'_>,
    owner: &'a crate::java_ir::TypeDecl,
    facts: &FactSet,
) -> Option<&'a crate::java_ir::MethodDecl> {
    use crate::java_ir::{CallKind, InvocationLayout, Member, Modifier};
    use crate::original_java_authority::{InvocationMode, ReceiverRole, VerifiedObjectEqualsContext};

    let Expr::Call { receiver: None, args, resolved, .. } = expr else { return None; };
    let selected = scope.method_selection(owner, expr).ok().flatten()?;
    let original = selected.original_selection();
    let names = owner.source_names.as_ref()?;
    let declaration = original.target_source_declaration()?;
    let int = JavaType::Primitive(PrimitiveType::Int);
    if original.context() != emitting
        || original.target_origin() != "SOURCE_DECLARED"
        || original.target_binary_owner() != names.binary
        || original.target_source_owner() != names.original_declaration.as_ref()
        || original.invocation_result_descriptor() != "I"
        || !original.instantiated_descriptor().ends_with(")I")
        || !original.declared_erasure_descriptor().ends_with(")I")
        || original.invocation_mode() != InvocationMode::Static
        || original.receiver_role() != ReceiverRole::None
        || original.declared_varargs()
        || original.argument_descriptors().len() != args.len()
    {
        return None;
    }
    let method = owner.members.iter().find_map(|member| match member {
        Member::Method(method)
        if VerifiedObjectEqualsContext::source_method_matches(declaration, method)
            && method.modifiers.contains(&Modifier::Static)
            && method.body.is_some()
            && method.return_type == int
            && method.name == original.java_name()
            && method.params.len() == args.len()
            && method.type_params.is_empty() => Some(method),
        _ => None,
    })?;
    if let Some(call) = resolved
        && (call.kind != CallKind::Static || call.return_type != int
            || ![&owner.name, &names.binary, &names.canonical].contains(&&call.declaring_type)
            || crate::java_signature::source_method_rust_name(method) != call.rust_name
            || !call.invocation_is_consistent()
            || call.invocation.as_ref().is_some_and(|receipt| receipt.layout != InvocationLayout::Fixed))
    {
        return None;
    }
    let parameters = method.params.iter().map(|param| param.ty.clone()).collect::<Vec<_>>();
    crate::native_operation_backend::default_member(&owner.name, &method.name, args.len(), &parameters, facts)
        .then_some(method)
}

pub struct StreamPlan<'a> {
    source: StreamSource<'a>,
    ops: Vec<StreamOp<'a>>,
    terminal: StreamTerminal<'a>,
    comparator_receiver: Option<&'a Expr>,
    collection_empty_add_changes: bool,
    source_element: StreamElement,
    terminal_element: StreamElement,
    actual: LoweredType,
    selected_element_may_be_null: bool,
    fresh_primitive_array: Option<RustSlotShape>,
    reference_array_unsupported: bool,
}

impl<'a> StreamPlan<'a> {
    pub fn source(&self) -> &StreamSource<'a> {
        &self.source
    }

    pub fn ops(&self) -> &[StreamOp<'a>] {
        &self.ops
    }

    pub fn terminal(&self) -> &StreamTerminal<'a> {
        &self.terminal
    }

    pub(crate) fn checked_string_integer_map_result_slot() -> RustSlotShape {
        RustSlotShape::for_storage(JavaType::Named {
            name: "java.util.Map".into(),
            args: vec![
                JavaType::String,
                JavaType::Named { name: "java.lang.Integer".into(), args: vec![] },
            ],
        })
    }

    pub(crate) fn checked_object_integer_map_result_slot(key: JavaType) -> RustSlotShape {
        let mut shape = RustSlotShape::for_storage(JavaType::Named {
            name: "java.util.Map".into(),
            args: vec![key, JavaType::Named { name: "java.lang.Integer".into(), args: vec![] }],
        });
        shape.view = crate::slot_shape::ViewShape::CheckedHashMap;
        shape
    }

    pub(crate) fn checked_integer_collector<'owner>(
        &self,
        expr: &Expr,
        facts: &FactSet,
        representations: Option<&crate::representation::RepresentationPlan>,
        scope: &crate::original_string_type_binding::PreparedConstructorBodyScope<'_>,
        source_owner: &'owner crate::java_ir::TypeDecl,
    ) -> Option<CheckedIntegerCollector<'owner>> {
        use crate::original_java_authority::{InvocationMode, ReceiverRole};

        if !crate::call_plan::native_reference_stream_default_backend(facts)
            || !self.ops.is_empty()
        {
            return None;
        }
        let StreamTerminal::CollectToMap { key, value } = &self.terminal else { return None; };
        let StreamLambdaBody::Expr(Expr::Var(key_name, _)) = key.body() else { return None; };
        if key_name != key.param_name() { return None; }
        let StreamLambdaBody::Expr(value) = value.body() else { return None; };
        let Expr::Call { receiver: Some(source), args, origin, .. } = expr else { return None; };
        let [collector] = args.as_slice() else { return None; };
        let emitting = origin.original_site()?.executable_context();
        let selected = |expr: &Expr, owner: &str, name: &str, erasure: &str, instantiated: &str,
                        mode: InvocationMode, receiver: ReceiverRole| {
            let Expr::Call { origin, args, .. } = expr else { return false; };
            let Some(site) = origin.original_site() else { return false; };
            if site.executable_context() != emitting { return false; }
            let Ok(Some(method)) = scope.method_selection(source_owner, expr) else { return false; };
            let method = method.original_selection();
            method.target_binary_owner() == owner
                && method.target_module() == "java.base"
                && method.target_origin() == "CLASS"
                && method.java_name() == name
                && method.declared_erasure_descriptor() == erasure
                && method.instantiated_descriptor() == instantiated
                && method.invocation_mode() == mode
                && method.receiver_role() == receiver
                && !method.declared_varargs()
                && method.argument_descriptors().len() == args.len()
                && method.modifiers().iter().any(|modifier| modifier == "PUBLIC")
        };
        let element = crate::types::without_nullable(&self.terminal_element.shape().java_ty);
        let string_key = self.terminal_element.shape().java_ty == JavaType::String;
        if string_key {
            let result = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                &Self::checked_string_integer_map_result_slot(), facts, representations?,
            );
            if !facts.java_string_identity_representation
                || crate::emit::emit_type(&result) != "std::collections::HashMap<JavaString, JavaBoxedInteger>"
            {
                return None;
            }
        } else if !matches!(element, JavaType::Named { name, args }
            if args.is_empty() && source_owner.type_params.contains(name))
        {
            return None;
        }
        const BOX: &str = "(I)Ljava/lang/Integer;";
        const COLLECTOR: &str = "(Ljava/util/function/Function;Ljava/util/function/Function;)Ljava/util/stream/Collector;";
        const STREAM: &str = "()Ljava/util/stream/Stream;";
        let reference = |name: &str| JavaType::Named { name: name.into(), args: vec![] };
        let default_owner = |owner| crate::native_operation_backend::default_owner(owner, facts);
        let default_member = |owner, name, args: &[JavaType]| {
            default_owner(owner) && crate::native_operation_backend::default_member(owner, name, args.len(), args, facts)
        };
        let function = reference("java.util.function.Function");
        let selected_collector = (!string_key || default_owner("java.lang.String"))
            && default_owner("java.util.Map")
            && default_member("java.util.Collection", "stream", &[])
            && default_member("java.util.stream.Stream", "collect", &[reference("java.util.stream.Collector")])
            && default_member("java.util.stream.Collectors", "toMap", &[function.clone(), function])
            && default_member("java.lang.Integer", "valueOf", &[JavaType::Primitive(PrimitiveType::Int)])
            && selected(source, "java.util.Collection", "stream", STREAM, STREAM,
                InvocationMode::Interface, ReceiverRole::Expression)
            && selected(expr, "java.util.stream.Stream", "collect",
            "(Ljava/util/stream/Collector;)Ljava/lang/Object;",
            "(Ljava/util/stream/Collector;)Ljava/util/Map;", InvocationMode::Interface, ReceiverRole::Expression)
            && selected(collector, "java.util.stream.Collectors", "toMap", COLLECTOR, COLLECTOR,
                InvocationMode::Static, ReceiverRole::Type);
        if !selected_collector { return None; }
        if string_key && selected(value, "java.lang.Integer", "valueOf", BOX, BOX,
            InvocationMode::Static, ReceiverRole::Type)
        {
            return Some(CheckedIntegerCollector::String(CheckedCollectorIntegerValue::Boxed));
        }
        let value_kind = if string_key && selected(value, "java.lang.String", "length", "()I", "()I",
            InvocationMode::Virtual, ReceiverRole::Expression)
            && default_member("java.lang.String", "length", &[])
        {
            CheckedCollectorIntegerValue::Primitive
        } else {
            CheckedCollectorIntegerValue::SourcePrimitive {
                owner: source_owner,
                method: selected_source_collector_integer_mapper(value, emitting, scope, source_owner, facts)?,
            }
        };
        let Expr::Call { type_args, .. } = expr else { return None; };
        if !type_args.is_empty() || !matches!(collector, Expr::Call { type_args, .. } if type_args.is_empty()) {
            return None;
        }
        let (target, mask) = scope.original_direct_method_return(source_owner, expr)?;
        let JavaType::Named { args, .. } = &target else { return None; };
        let [target_key, mapped] = args.as_slice() else { return None; };
        let mapped = mask.child(crate::original_string_type_binding::TypeTransportStep::Argument(1))?
            .bootstrap_class_name(mapped)?;
        if mask.bootstrap_class_name(&target) != Some("java.util.Map") || mapped != "java.lang.Integer" {
            return None;
        }
        if string_key {
            Some(CheckedIntegerCollector::String(value_kind))
        } else if target_key == element {
            Some(CheckedIntegerCollector::Object(value_kind))
        } else {
            None
        }
    }

    pub(crate) fn collection_empty_add_changes(&self) -> bool {
        self.collection_empty_add_changes
    }

    /// A materialization/consumer may copy these reference values, but a
    /// non-null filter or a value-producing map establishes a new domain.
    pub(crate) fn forwards_source_reference_domain(&self) -> bool {
        fn forwards(expr: &Expr, param: &str) -> bool {
            match expr {
                Expr::Var(name, _) => name == param,
                Expr::Cast { ty, expr, .. }
                    if !matches!(ty, JavaType::Primitive(_) | JavaType::Void) =>
                {
                    forwards(expr, param)
                }
                _ => false,
            }
        }
        self.ops.iter().all(|op| match op {
            StreamOp::Filter(FilterPlan::Predicate(_)) => true,
            StreamOp::Map { lambda, .. } => lambda
                .body()
                .return_expr()
                .is_some_and(|expr| forwards(expr, lambda.param_name())),
            _ => false,
        })
    }

    pub fn source_element(&self) -> &StreamElement {
        &self.source_element
    }

    pub(crate) fn find_first_may_throw_null_element(&self) -> bool {
        matches!(self.terminal, StreamTerminal::FindFirst | StreamTerminal::ComparatorExtremum { .. }) && self.selected_element_may_be_null
    }

    pub(crate) fn comparator_extremum_callback(&self) -> Option<(&Expr, &RustSlotShape)> {
        match self.terminal { StreamTerminal::ComparatorExtremum { comparator, .. } => Some((comparator, self.terminal_element.shape())), _ => None }
    }

    pub(crate) fn comparator_extremum_receiver(&self) -> Option<&'a Expr> {
        self.comparator_receiver
    }

    /// Controlled publication after ordinary lowering produced the complete
    /// native receiver. Its physical stored child, not Java's boxed nominal T,
    /// owns the new terminal slot. This is an unfused fallback, not authority
    /// to rewrite a SOURCE factory or invent a native backend.
    pub(crate) fn with_produced_comparator_source(
        &self, produced: &RustSlotShape, env: &TypeEnv, facts: &FactSet,
        representations: &crate::representation::RepresentationPlan,
    ) -> Option<StreamPlan<'a>> {
        let receiver = self.comparator_receiver?;
        let StreamTerminal::ComparatorExtremum { maximum, comparator } = self.terminal else { return None; };
        if !crate::call_plan::native_reference_stream_default_backend(facts) { return None; }
        let required = crate::types::without_nullable(&produced.java_ty);
        if !matches!(required, JavaType::Named { name, args }
            if crate::stdlib::canonical_external_receiver_type_key(name) == "Stream" && args.len() == 1)
            || crate::effective_facts::EffectiveFacts::new(facts).parsed_source_controls_native_carrier(required)
        { return None; }
        let mut stored = produced.clone(); stored.java_ty = required.clone();
        let child = crate::shape_projection::native_collection_stored_child_shape(&stored, 0, facts, representations)?;
        if matches!(crate::types::without_nullable(&child.java_ty), JavaType::Unknown(_) | JavaType::Void) { return None; }
        let actual = LoweredType::Slot(Box::new(stream_reference_extremum_result_shape_with_context(child.clone(), env, facts)));
        Some(StreamPlan {
            source: StreamSource { expr: receiver, optional_sequence: crate::types::nullable_element_type(&produced.java_ty).is_some(),
                iteration: StreamSourceIteration::OwnedValue, range: None },
            ops: vec![], terminal: StreamTerminal::ComparatorExtremum { maximum, comparator },
            comparator_receiver: Some(receiver), collection_empty_add_changes: true,
            source_element: StreamElement::new(child.clone()), terminal_element: StreamElement::new(child.clone()),
            actual, selected_element_may_be_null: crate::types::nullable_element_type(&child.java_ty).is_some(),
            fresh_primitive_array: None, reference_array_unsupported: false,
        })
    }

    pub fn actual(&self) -> &LoweredType {
        &self.actual
    }

    pub(crate) fn fresh_primitive_array_result(&self) -> Option<&RustSlotShape> {
        self.fresh_primitive_array.as_ref()
    }

    pub(crate) fn reference_array_is_unsupported(&self) -> bool {
        self.reference_array_unsupported
    }

    /// Callbacks reached by consuming this pipeline, with their Java input
    /// types. An iterator terminal transfers traversal to its caller and does
    /// not execute the callbacks here.
    pub(crate) fn visit_consumed_callbacks(
        &self,
        visit: &mut impl FnMut(&LambdaPlan<'a>, &RustSlotShape),
    ) {
        if matches!(self.terminal, StreamTerminal::Iterator) {
            return;
        }
        self.visit_callbacks(visit);
    }

    /// Callback input contracts apply even when execution is transferred to
    /// an iterator consumer. Keep type flow separate from invocation effects.
    pub(crate) fn visit_callbacks(&self, visit: &mut impl FnMut(&LambdaPlan<'a>, &RustSlotShape)) {
        let mut input = self.source_element.shape();
        for op in &self.ops {
            match op {
                StreamOp::Filter(FilterPlan::Predicate(lambda)) => visit(lambda, input),
                StreamOp::Filter(FilterPlan::NonNull { output_shape, .. }) => input = output_shape,
                StreamOp::Map {
                    lambda,
                    output_shape,
                }
                | StreamOp::MapToPrimitive {
                    lambda,
                    output_shape,
                } => {
                    visit(lambda, input);
                    input = output_shape;
                }
                // Flat-map callback inputs require the nested pipeline's
                // cardinality/element contract, not the preceding item type.
                StreamOp::FlatMap(_) => return,
                StreamOp::IntegralDistinct => {},
            }
        }
        match &self.terminal {
            StreamTerminal::AnyMatch(lambda)
            | StreamTerminal::AllMatch(lambda)
            | StreamTerminal::ForEach(lambda) => visit(lambda, input),
            StreamTerminal::CollectToMap { key, value } => {
                visit(key, input);
                visit(value, input);
            }
            _ => {}
        }
    }
}

pub struct StreamSource<'a> {
    expr: &'a Expr,
    optional_sequence: bool,
    iteration: StreamSourceIteration,
    range: Option<StreamSourceRange<'a>>,
}

impl<'a> StreamSource<'a> {
    pub fn expr(&self) -> &'a Expr {
        self.expr
    }

    pub fn optional_sequence(&self) -> bool {
        self.optional_sequence
    }

    pub fn iteration(&self) -> StreamSourceIteration {
        self.iteration
    }

    pub fn range(&self) -> Option<StreamSourceRange<'a>> {
        self.range
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StreamSourceRange<'a> {
    JavaArrays { from: &'a Expr, to: &'a Expr },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamElement {
    shape: RustSlotShape,
}

impl StreamElement {
    pub fn new(shape: RustSlotShape) -> Self {
        Self { shape }
    }

    pub fn shape(&self) -> &RustSlotShape {
        &self.shape
    }
}

pub enum StreamOp<'a> {
    Filter(FilterPlan<'a>),
    Map {
        lambda: LambdaPlan<'a>,
        output_shape: RustSlotShape,
    },
    MapToPrimitive {
        lambda: LambdaPlan<'a>,
        output_shape: RustSlotShape,
    },
    FlatMap(FlatMapPlan<'a>),
    /// Only native IntStream/LongStream equality, never Object or floating equality.
    IntegralDistinct,
}

pub enum FilterPlan<'a> {
    Predicate(LambdaPlan<'a>),
    NonNull {
        input_shape: RustSlotShape,
        output_shape: RustSlotShape,
    },
}

pub enum StreamTerminal<'a> {
    Sum,
    PrimitiveExtremum {
        maximum: bool,
    },
    ComparatorExtremum {
        maximum: bool,
        comparator: &'a Expr,
    },
    Count,
    ForEach(LambdaPlan<'a>),
    Iterator,
    Reduce(ReducePlan<'a>),
    Collect(JavaCollectionKind),
    CollectToMap {
        key: LambdaPlan<'a>,
        value: LambdaPlan<'a>,
    },
    Join {
        delimiter: Option<&'a Expr>,
        affixes: Option<(&'a Expr, &'a Expr)>,
    },
    ToArray,
    FindFirst,
    AnyMatch(LambdaPlan<'a>),
    AllMatch(LambdaPlan<'a>),
}

pub struct ReducePlan<'a> {
    identity: &'a Expr,
    accumulator: ReduceLambdaPlan<'a>,
}

impl<'a> ReducePlan<'a> {
    pub fn identity(&self) -> &'a Expr {
        self.identity
    }

    pub fn accumulator(&self) -> &ReduceLambdaPlan<'a> {
        &self.accumulator
    }
}

#[derive(Clone)]
pub struct LambdaPlan<'a> {
    param_name: String,
    rust_param_name: String,
    body: StreamLambdaBody<'a>,
}

impl<'a> LambdaPlan<'a> {
    pub fn param_name(&self) -> &str {
        &self.param_name
    }

    pub fn rust_param_name(&self) -> &str {
        &self.rust_param_name
    }

    pub fn body(&self) -> StreamLambdaBody<'a> {
        self.body
    }

    pub(crate) fn with_method_reference_target(&self, target: &'a str) -> Option<Self> {
        let StreamLambdaBody::MethodReference { method, .. } = self.body else {
            return None;
        };
        Some(Self {
            param_name: self.param_name.clone(),
            rust_param_name: self.rust_param_name.clone(),
            body: StreamLambdaBody::MethodReference {
                target,
                method,
                receiver: None,
            },
        })
    }
}

pub struct ReduceLambdaPlan<'a> {
    left_param_name: String,
    left_rust_param_name: String,
    right_param_name: String,
    right_rust_param_name: String,
    body: StreamLambdaBody<'a>,
}

impl<'a> ReduceLambdaPlan<'a> {
    pub fn left_param_name(&self) -> &str {
        &self.left_param_name
    }

    pub fn left_rust_param_name(&self) -> &str {
        &self.left_rust_param_name
    }

    pub fn right_param_name(&self) -> &str {
        &self.right_param_name
    }

    pub fn right_rust_param_name(&self) -> &str {
        &self.right_rust_param_name
    }

    pub fn body(&self) -> StreamLambdaBody<'a> {
        self.body
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StreamLambdaBody<'a> {
    Expr(&'a Expr),
    Block(&'a Block),
    MethodReference {
        target: &'a str,
        method: &'a str,
        receiver: Option<&'a Expr>,
    },
}

impl<'a> StreamLambdaBody<'a> {
    pub fn return_expr(self) -> Option<&'a Expr> {
        match self {
            StreamLambdaBody::Expr(expr) => Some(expr),
            StreamLambdaBody::Block(block) => block.statements.last().and_then(|stmt| match stmt {
                Stmt::Return(Some(expr)) => Some(expr),
                _ => None,
            }),
            StreamLambdaBody::MethodReference { .. } => None,
        }
    }

    pub fn prefix_statements(self) -> &'a [Stmt] {
        match self {
            StreamLambdaBody::Expr(_) => &[],
            StreamLambdaBody::Block(block) => {
                let len = block.statements.len();
                if matches!(block.statements.last(), Some(Stmt::Return(Some(_)))) {
                    &block.statements[..len - 1]
                } else {
                    &block.statements
                }
            }
            StreamLambdaBody::MethodReference { .. } => &[],
        }
    }
}

pub enum FlatMapPlan<'a> {
    CollectionStreamMethodReference {
        param_name: String,
    },
    LambdaCollectionStream(LambdaCollectionStreamPlan<'a>),
    LambdaStreamChain {
        lambda: LambdaPlan<'a>,
        pipeline: Box<StreamSubPipeline<'a>>,
    },
}

pub struct LambdaCollectionStreamPlan<'a> {
    lambda: LambdaPlan<'a>,
    source: &'a Expr,
    optional_sequence: bool,
    iteration: StreamSourceIteration,
}

impl<'a> LambdaCollectionStreamPlan<'a> {
    pub fn lambda(&self) -> &LambdaPlan<'a> {
        &self.lambda
    }

    pub fn source(&self) -> &'a Expr {
        self.source
    }

    pub fn optional_sequence(&self) -> bool {
        self.optional_sequence
    }

    pub fn iteration(&self) -> StreamSourceIteration {
        self.iteration
    }
}

pub struct StreamSubPipeline<'a> {
    source: StreamSource<'a>,
    ops: Vec<StreamOp<'a>>,
    source_element: StreamElement,
    output_shape: RustSlotShape,
}

impl<'a> StreamSubPipeline<'a> {
    pub fn source(&self) -> &StreamSource<'a> {
        &self.source
    }

    pub fn ops(&self) -> &[StreamOp<'a>] {
        &self.ops
    }

    pub fn source_element(&self) -> &StreamElement {
        &self.source_element
    }

    pub fn output_shape(&self) -> &RustSlotShape {
        &self.output_shape
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSourceIteration {
    Borrowed,
    OwnedValue,
}

pub fn build_stream_plan<'a>(
    expr: &'a Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<StreamPlan<'a>> {
    build_stream_plan_core(expr, env, facts, None)
}

pub fn build_stream_plan_for_slot<'a>(
    expr: &'a Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<StreamPlan<'a>> {
    // Compatibility entry point: a destination slot must not invent a
    // terminal operation for an intermediate primitive stream.
    build_stream_plan_core(expr, env, facts, None)
}

pub(crate) fn build_stream_plan_with_shape_context<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: ExprShapeContext<'_>,
    facts: &FactSet,
) -> Option<StreamPlan<'a>> {
    build_stream_plan_core(expr, env.type_env(), facts, Some((env, ctx)))
}

fn build_stream_plan_core<'a>(
    expr: &'a Expr,
    env: &TypeEnv,
    facts: &FactSet,
    shape_context: Option<(&ShapeEnv, ExprShapeContext<'_>)>,
) -> Option<StreamPlan<'a>> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };

    let terminal = match name.as_str() {
        "sum" if args.is_empty() => StreamTerminal::Sum,
        "min" | "max" if args.is_empty() => StreamTerminal::PrimitiveExtremum {
            maximum: name == "max",
        },
        "min" | "max" if args.len() == 1 => StreamTerminal::ComparatorExtremum {
            maximum: name == "max", comparator: &args[0],
        },
        "count" if args.is_empty() => StreamTerminal::Count,
        "forEach" | "for_each" | "forEachOrdered" | "for_each_ordered" if args.len() == 1 => {
            StreamTerminal::ForEach(unary_lambda_plan(&args[0], true)?)
        }
        "iterator" if args.is_empty() => StreamTerminal::Iterator,
        "reduce" if args.len() == 2 => StreamTerminal::Reduce(ReducePlan {
            identity: &args[0],
            accumulator: reduce_lambda_plan(&args[1])?,
        }),
        "collect" if args.len() == 1 => stream_collect_terminal(&args[0], env, facts)?,
        "toArray" | "to_array" if args.is_empty() => StreamTerminal::ToArray,
        "findFirst" if args.is_empty() => StreamTerminal::FindFirst,
        "anyMatch" | "any_match" if args.len() == 1 => {
            StreamTerminal::AnyMatch(lambda_plan(&args[0])?)
        }
        "allMatch" | "all_match" if args.len() == 1 => {
            StreamTerminal::AllMatch(lambda_plan(&args[0])?)
        }
        _ => return None,
    };
    // Comparator extrema belong to reference Stream, even when map scalarizes
    // its boxed element. A primitive stream or a SOURCE lookalike has no grant.
    if matches!(terminal, StreamTerminal::ComparatorExtremum { .. }) {
        let selected_reference = match expr {
            Expr::Call { resolved: Some(call), .. } => call.kind == crate::java_ir::CallKind::Instance
                && crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type) == "Stream"
                && !crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts),
            _ => false,
        };
        let receiver_ty = crate::types::infer_expr_type(receiver, env);
        let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
        let typed_reference = matches!(&receiver_ty, JavaType::Named { name, .. }
            if crate::stdlib::canonical_external_receiver_type_key(name) == "Stream"
                && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts));
        if !(selected_reference || typed_reference)
            || stream_call_is_source_implementation(expr, env, facts)
            || !crate::call_plan::native_reference_stream_operation_backend(
                name,
                &crate::call_plan::native_reference_stream_argument_types(name, args, env),
                facts,
            )
        {
            return None;
        }
    }
    let chain_root = receiver;
    let source_spec = receiver_source_spec(chain_root)
        .filter(|spec| !stream_chain_has_source_operation(chain_root, spec.expr, env, facts));
    let stored_stream = source_spec.is_none() && native_stored_stream_source(chain_root, env, facts)
        && match crate::types::without_nullable(&crate::types::infer_expr_type(chain_root, env)) {
            JavaType::Named { name, .. }
                if crate::stdlib::canonical_external_receiver_type_key(name) == "Stream" =>
                    crate::native_collection_stream_birth::default_stream_backend(facts),
            _ => true, // Primitive stream owners retain their own selection.
        };
    let source_spec = source_spec.or_else(|| {
        stored_stream.then_some(StreamSourceSpec {
            expr: chain_root,
            range: None,
        })
    })?;
    let source_expr = source_spec.expr;
    let source_shape = match shape_context {
        Some((shape_env, shape_ctx)) => {
            crate::stream_shape::infer_stream_source_element_shape_with_context(
                source_expr,
                shape_env,
                shape_ctx,
                facts,
            )?
        }
        None => infer_stream_source_element_shape_with_facts(source_expr, env, facts)?,
    };
    let (source, ops, current_shape) = if stored_stream {
        (chain_root.as_ref(), Vec::new(), source_shape.clone())
    } else {
        collect_stream_chain(chain_root, source_shape.clone(), env, facts)?
    };
    let fresh_primitive_array = fresh_primitive_stream_array_result_shape(expr, env, facts);
    let reference_array_unsupported = native_reference_stream_array_is_unsupported(expr, env, facts);
    let actual = if reference_array_unsupported {
        LoweredType::from_java(JavaType::Array(Box::new(JavaType::Named { name: "java.lang.Object".into(), args: vec![] })))
    } else {
        fresh_primitive_array.as_ref().map(|shape| LoweredType::Slot(Box::new(shape.clone())))
            .unwrap_or_else(|| stream_terminal_actual(&terminal, current_shape.clone(), env, facts))
    };
    let collection_empty_add_changes = if matches!(terminal, StreamTerminal::Collect(_)) {
        match args.first() {
            Some(Expr::Call { args: factory, .. }) => match factory.as_slice() {
                [Expr::MethodReference { target, method, .. }] if method == "new" => {
                    crate::stdlib::native_list_empty_add_changes(
                        env.static_type_alias(target).unwrap_or(target),
                    )
                }
                _ => true,
            },
            _ => true,
        }
    } else {
        true
    };
    Some(StreamPlan {
        source: StreamSource {
            expr: source,
            optional_sequence: stream_source_is_optional_sequence(source, env, facts),
            iteration: if shape_context.is_some_and(|(env, ctx)| {
                let shape = infer_expr_shape_with_context(source, env, ctx);
                let ty = shape
                    .optional_element_type()
                    .unwrap_or_else(|| shape.java_ty.clone());
                // Native storage lends elements; borrowing a protocol/factory
                // object alone does not imply its iterator lends its payload.
                matches!(
                    shape.ownership,
                    crate::slot_shape::OwnershipShape::SharedBorrow
                        | crate::slot_shape::OwnershipShape::MutableBorrow
                ) && !crate::effective_facts::EffectiveFacts::new(facts)
                    .parsed_source_controls_native_carrier(&ty)
                    && ((matches!(ty, JavaType::Array(_)) && !shape.native_allocation.shared())
                        || crate::stdlib::java_collection_kind_for_type(&ty).is_some())
            }) {
                StreamSourceIteration::Borrowed
            } else {
                stream_source_iteration(source)
            },
            range: source_spec.range,
        },
        ops,
        comparator_receiver: matches!(terminal, StreamTerminal::ComparatorExtremum { .. }).then_some(receiver.as_ref()),
        terminal,
        collection_empty_add_changes,
        selected_element_may_be_null: crate::types::nullable_element_type(&current_shape.java_ty).is_some(),
        source_element: StreamElement::new(source_shape),
        terminal_element: StreamElement::new(current_shape),
        actual,
        fresh_primitive_array,
        reference_array_unsupported,
    })
}

// The selected SOURCE declaration owns its body. Its result may still be
// the ordinary receiver/source of a later native stream operation.
fn stream_call_is_source_implementation(expr: &Expr, env: &TypeEnv, facts: &FactSet) -> bool {
    let Expr::Call { receiver, name, resolved, .. } = expr else { return false; };
    resolved.as_ref().is_some_and(|call|
        crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts))
        || (matches!(name.as_str(), "stream" | "parallelStream" | "parallel_stream" | "range" | "range_closed")
            && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                if crate::call_plan::java_type_owner_is_parsed_source(owner, env, facts)))
}

// Inspect only operations which the candidate plan would peel. The exact
// source expression is lowered normally and must not lose a SOURCE getter's
// call, effects, null checks or returned header. A SOURCE-controlled peeled
// operation instead falls back to the complete native-stream result root.
// A replaced collection birth likewise remains an ordinary call: peeling it
// would otherwise reenter the retained native collection iterator renderer.
fn stream_chain_has_source_operation(expr: &Expr, source: &Expr, env: &TypeEnv, facts: &FactSet) -> bool {
    if std::ptr::eq(expr, source) {
        // Range factories are themselves synthesized by the stream plan,
        // rather than lowered as an ordinary collection source expression.
        return matches!(expr, Expr::Call { name, .. } if matches!(name.as_str(), "range" | "range_closed"))
            && stream_call_is_source_implementation(expr, env, facts);
    }
    if stream_call_is_source_implementation(expr, env, facts) { return true; }
    // Arrays.stream's selected source is an argument, not its static owner
    // receiver. Its exact factory admission is shared with call planning.
    if crate::call_plan::native_arrays_stream_factory_source(expr, env, facts)
        .is_some_and(|argument| std::ptr::eq(argument, source))
    { return false; }
    if let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr
        && name == "stream" && args.is_empty()
    {
        let ty = crate::types::infer_expr_type(receiver, env);
        let JavaType::Named { name: owner, args } = crate::types::without_nullable(&ty)
            else { return true; };
        if args.len() != 1 || env.is_type_parameter_name(owner)
            || crate::call_plan::java_type_owner_is_parsed_source(owner, env, facts)
            || !crate::native_collection_stream_birth::default_collection_operation(owner, facts)
        { return true; }
        if let Some(call) = resolved {
            if call.kind != crate::java_ir::CallKind::Instance
                || !call.invocation_is_consistent() || !call.arg_target_types.is_empty()
                || env.is_type_parameter_name(&call.declaring_type)
                || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)
                || !crate::native_collection_stream_birth::default_collection_operation(&call.declaring_type, facts)
            { return true; }
            if let Some(invocation) = &call.invocation
                && (invocation.declaration.java_name != "stream"
                    || !invocation.declaration.declared_params.is_empty())
            { return true; }
            let JavaType::Named { name, args } = crate::types::without_nullable(&call.return_type)
                else { return true; };
            if !crate::call_plan::native_static_owner_matches(name, "Stream") || args.len() != 1
            { return true; }
        }
    }
    match expr {
        Expr::Call { receiver: Some(receiver), .. } => stream_chain_has_source_operation(receiver, source, env, facts),
        _ => true, // a mismatching source cut grants no peeling authority
    }
}

pub(crate) fn native_stored_stream_source(expr: &Expr, env: &TypeEnv, facts: &FactSet) -> bool {
    let ty = crate::types::infer_expr_type(expr, env);
    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
    matches!(crate::types::without_nullable(&ty), JavaType::Named { name, .. }
        if (crate::stdlib::canonical_external_receiver_type_key(name) == "Stream"
            || crate::call_plan::PrimitiveStreamKind::for_owner(name).is_some())
            && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts))
}

/// Reference Stream.toArray() selects Object[], even when a representation
/// scalarizes T. Its erased reference-array descriptor/element boxing contract
/// is separate from primitive streams and is not implemented by Vec<T>.
pub(crate) fn native_reference_stream_array_is_unsupported(expr: &Expr, env: &TypeEnv, facts: &FactSet) -> bool {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return false; };
    if !matches!(name.as_str(), "toArray" | "to_array") || !args.is_empty()
        || resolved.as_ref().is_some_and(|call| crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)) {
        return false;
    }
    if resolved.as_ref().is_some_and(|call| call.kind == crate::java_ir::CallKind::Instance
        && crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type) == "Stream") {
        // The selected Java descriptor also applies through a type-variable
        // receiver. No physical lowering authority is needed to reject its
        // currently unrepresented Object[] result.
        return true;
    }
    let ty = crate::types::infer_expr_type(receiver, env);
    matches!(crate::types::without_nullable(&ty), JavaType::Named { name, .. }
        if crate::stdlib::canonical_external_receiver_type_key(name) == "Stream"
            && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts))
}

/// The zero-argument primitive stream operation allocates its descriptor's
/// primitive array. Physical scalar payloads (e.g. Stream<Integer>) do not
/// establish that descriptor, nor does a destination array slot.
pub(crate) fn fresh_primitive_stream_array_result_shape(
    expr: &Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if !matches!(name.as_str(), "toArray" | "to_array") || !args.is_empty()
        || resolved.as_ref().is_some_and(|call|
            crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)) {
        return None;
    }
    let ty = crate::types::infer_expr_type(receiver, env);
    let JavaType::Named { name, .. } = crate::types::without_nullable(&ty) else { return None; };
    if crate::call_plan::java_type_owner_is_parsed_source(name, env, facts) { return None; }
    let primitive = crate::stdlib::primitive_stream_payload(name)?;
    let array = JavaType::Array(Box::new(JavaType::Primitive(primitive)));
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || crate::stdlib::primitive_stream_payload(&call.declaring_type) != Some(primitive)
            || crate::types::without_nullable(&call.return_type) != &array {
            return None;
        }
    }
    Some(RustSlotShape::for_storage(array))
}

fn stream_source_is_optional_sequence(source: &Expr, env: &TypeEnv, facts: &FactSet) -> bool {
    let source_ty = crate::types::infer_expr_type(source, env);
    let Some(element_ty) = crate::types::optional_element_type(&source_ty) else {
        return false;
    };
    crate::types::stream_element_type(&element_ty).is_some()
        || crate::stream_shape::stream_source_capability_policy(&element_ty, facts)
            .capability_element()
            .is_some()
}

fn stream_collect_terminal<'a>(
    expr: &'a Expr,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<StreamTerminal<'a>> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let owner = match receiver.as_ref() {
        Expr::Var(owner, _) if env.local_type(owner).is_none() && env.field_type(owner).is_none() => {
            env.static_type_alias(owner).unwrap_or(owner).to_string()
        }
        // Qualified Java names are FieldAccess chains in the source IR.
        // Reuse their resolved declaration identity instead of reconstructing
        // a path or guessing from the final spelling.
        Expr::FieldAccess(_, _, _) => {
            let written_owner = crate::stdlib::qualified_static_owner_java_name(receiver)?;
            let root = written_owner.split('.').next()?;
            if env.local_type(root).is_some() || env.field_type(root).is_some() {
                return None;
            }
            resolved
                .as_ref()
                .filter(|call| call.kind == crate::java_ir::CallKind::Static)
                .map(|call| call.declaring_type.clone())
                .unwrap_or(written_owner)
        }
        _ => return None,
    };
    let root = owner.split('.').next()?;
    if env.local_type(root).is_some()
        || env.field_type(root).is_some()
        || crate::stdlib::canonical_external_receiver_type_key(&owner) != "Collectors"
        || crate::call_plan::java_type_owner_is_parsed_source(&owner, env, facts)
    {
        return None;
    }
    match (name.as_str(), args.as_slice()) {
        ("toList" | "to_list", []) => Some(StreamTerminal::Collect(JavaCollectionKind::List)),
        ("toSet" | "to_set", []) => Some(StreamTerminal::Collect(JavaCollectionKind::Set)),
        ("toCollection" | "to_collection", [Expr::MethodReference { target, method, .. }])
            if method == "new" =>
        {
            let owner = env.static_type_alias(target).unwrap_or(target);
            if crate::call_plan::java_type_owner_is_parsed_source(owner, env, facts) {
                return None;
            }
            let kind =
                crate::stdlib::native_collection_constructor_kind_for_type(&JavaType::Named {
                    name: owner.to_string(),
                    args: Vec::new(),
                })?;
            // Collection-kind classification also includes queues. A List
            // collector must prove List operations/type tests are valid;
            // queue/sorted/custom suppliers need their own construction plan.
            if kind == JavaCollectionKind::List
                && !crate::stdlib::is_known_java_platform_subtype(owner, "java.util.List")
            {
                return None;
            }
            // Reuse the existing native collection terminals and their
            // element-carrier conversion. Ordered/set variants without a
            // modeled collector retain the ordinary unsupported path.
            matches!(
                kind,
                JavaCollectionKind::List
                    | JavaCollectionKind::Set
                    | JavaCollectionKind::InsertionOrderedSet
            )
            .then_some(StreamTerminal::Collect(kind))
        }
        ("joining", []) => Some(StreamTerminal::Join {
            delimiter: None,
            affixes: None,
        }),
        ("joining", [delimiter]) => Some(StreamTerminal::Join {
            delimiter: Some(delimiter),
            affixes: None,
        }),
        ("joining", [delimiter, prefix, suffix]) => Some(StreamTerminal::Join {
            delimiter: Some(delimiter),
            affixes: Some((prefix, suffix)),
        }),
        ("toMap" | "to_map", [key, value]) => Some(StreamTerminal::CollectToMap {
            key: lambda_plan(key)?,
            value: lambda_plan(value)?,
        }),
        _ => None,
    }
}

fn receiver_source(expr: &Expr) -> Option<&Expr> {
    receiver_source_spec(expr).map(|spec| spec.expr)
}

#[derive(Debug, Clone, Copy)]
struct StreamSourceSpec<'a> {
    expr: &'a Expr,
    range: Option<StreamSourceRange<'a>>,
}

fn receiver_source_spec(expr: &Expr) -> Option<StreamSourceSpec<'_>> {
    collect_stream_chain_source(expr)
}

pub(crate) fn stream_chain_source_expression(expr: &Expr) -> Option<&Expr> {
    let Expr::Call {
        receiver: Some(chain),
        ..
    } = expr
    else {
        return None;
    };
    collect_stream_chain_source(chain).map(|source| source.expr)
}

fn collect_stream_chain_source(expr: &Expr) -> Option<StreamSourceSpec<'_>> {
    let Expr::Call {
        receiver,
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };

    match name.as_str() {
        "stream" | "parallelStream" | "parallel_stream" if args.is_empty() => receiver
            .as_deref()
            .map(|expr| StreamSourceSpec { expr, range: None }),
        "stream"
            if args.len() == 1
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "Arrays") =>
        {
            args.first()
                .map(|expr| StreamSourceSpec { expr, range: None })
        }
        "stream"
            if args.len() == 3
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "Arrays") =>
        {
            Some(StreamSourceSpec {
                expr: &args[0],
                range: Some(StreamSourceRange::JavaArrays {
                    from: &args[1],
                    to: &args[2],
                }),
            })
        }
        "range" | "range_closed"
            if args.len() == 2
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "IntStream") =>
        {
            Some(StreamSourceSpec { expr, range: None })
        }
        "filter" | "map" | "mapToInt" | "map_to_int" | "mapToLong" | "map_to_long"
        | "mapToDouble" | "map_to_double" | "mapToObj" | "map_to_obj" | "flatMap" | "flat_map"
            if args.len() == 1 =>
        {
            collect_stream_chain_source(receiver.as_deref()?)
        }
        "distinct" if args.is_empty() => collect_stream_chain_source(receiver.as_deref()?),
        "reduce" if args.len() == 2 => collect_stream_chain_source(receiver.as_deref()?),
        _ => None,
    }
}

fn collect_stream_chain<'a>(
    expr: &'a Expr,
    input_shape: RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<(&'a Expr, Vec<StreamOp<'a>>, RustSlotShape)> {
    let Expr::Call {
        receiver,
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };

    match name.as_str() {
        "stream" | "parallelStream" | "parallel_stream" if args.is_empty() => receiver
            .as_deref()
            .map(|source| (source, Vec::new(), input_shape)),
        "stream"
            if args.len() == 1
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "Arrays") =>
        {
            args.first().map(|source| (source, Vec::new(), input_shape))
        }
        "stream"
            if args.len() == 3
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "Arrays") =>
        {
            args.first().map(|source| (source, Vec::new(), input_shape))
        }
        "range" | "range_closed"
            if args.len() == 2
                && matches!(receiver.as_deref(), Some(Expr::Var(owner, _))
                    if crate::stdlib::canonical_external_receiver_type_key(owner) == "IntStream") =>
        {
            Some((expr, Vec::new(), input_shape))
        }
        "filter" if args.len() == 1 => {
            let (source, mut ops, current_shape) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            if is_non_null_filter_arg(&args[0]) {
                let output_shape = non_null_filter_output_shape(&current_shape);
                ops.push(StreamOp::Filter(FilterPlan::NonNull {
                    input_shape: current_shape,
                    output_shape: output_shape.clone(),
                }));
                Some((source, ops, output_shape))
            } else {
                ops.push(StreamOp::Filter(FilterPlan::Predicate(lambda_plan(
                    &args[0],
                )?)));
                Some((source, ops, current_shape))
            }
        }
        "map" if args.len() == 1 => {
            let lambda = lambda_plan(&args[0])?;
            let (source, mut ops, current_shape) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            let receiver_type = crate::types::infer_expr_type(receiver.as_deref()?, env);
            if let JavaType::Named { name, .. } = &receiver_type
                && let Some(primitive) = crate::stdlib::primitive_stream_payload(name)
            {
                let output_shape = RustSlotShape::for_storage(JavaType::Primitive(primitive));
                ops.push(StreamOp::MapToPrimitive {
                    lambda,
                    output_shape: output_shape.clone(),
                });
                return Some((source, ops, output_shape));
            }
            let output_shape =
                infer_stream_lambda_output_shape(&lambda, &current_shape, env, facts);
            ops.push(StreamOp::Map {
                lambda,
                output_shape: output_shape.clone(),
            });
            Some((source, ops, output_shape))
        }
        "mapToObj" | "map_to_obj" if args.len() == 1 => {
            let lambda = lambda_plan(&args[0])?;
            let (source, mut ops, current_shape) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            let output_shape =
                infer_stream_lambda_output_shape(&lambda, &current_shape, env, facts);
            ops.push(StreamOp::Map {
                lambda,
                output_shape: output_shape.clone(),
            });
            Some((source, ops, output_shape))
        }
        "mapToInt" | "map_to_int" | "mapToLong" | "map_to_long" | "mapToDouble"
        | "map_to_double"
            if args.len() == 1 =>
        {
            let lambda = lambda_plan(&args[0])?;
            let (source, mut ops, _) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            let primitive = match name.as_str() {
                "mapToDouble" | "map_to_double" => PrimitiveType::Double,
                "mapToLong" | "map_to_long" => PrimitiveType::Long,
                _ => PrimitiveType::Int,
            };
            let output_shape = RustSlotShape::for_storage(JavaType::Primitive(primitive));
            ops.push(StreamOp::MapToPrimitive {
                lambda,
                output_shape: output_shape.clone(),
            });
            Some((source, ops, output_shape))
        }
        "distinct" if args.is_empty() => {
            let (source, mut ops, current_shape) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            if !integral_stream_element(&current_shape.java_ty)
                || !native_integral_stream_type(&crate::types::infer_expr_type(receiver.as_deref()?, env)) { return None; }
            ops.push(StreamOp::IntegralDistinct);
            Some((source, ops, current_shape))
        }
        "flatMap" | "flat_map" if args.len() == 1 => {
            let (source, mut ops, current_shape) =
                collect_stream_chain(receiver.as_deref()?, input_shape, env, facts)?;
            let flat_map = flat_map_plan(&args[0], &current_shape, env, facts)?;
            let output_shape = infer_flat_map_output_shape(&flat_map, &current_shape, env, facts)?;
            ops.push(StreamOp::FlatMap(flat_map));
            Some((source, ops, output_shape))
        }
        _ => None,
    }
}

fn stream_source_iteration(source: &Expr) -> StreamSourceIteration {
    match source {
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if args.len() == 2
            && matches!(receiver.as_ref(), Expr::Var(owner, _)
                if crate::stdlib::canonical_external_receiver_type_key(owner) == "IntStream")
            && matches!(name.as_str(), "range" | "range_closed") =>
        {
            StreamSourceIteration::OwnedValue
        }
        Expr::Var(_, _) | Expr::FieldAccess(_, _, _) | Expr::ArrayAccess(_, _) => {
            StreamSourceIteration::Borrowed
        }
        _ => StreamSourceIteration::OwnedValue,
    }
}

fn lambda_plan(lambda: &Expr) -> Option<LambdaPlan<'_>> {
    unary_lambda_plan(lambda, false)
}

fn unary_lambda_plan(lambda: &Expr, allows_void_block: bool) -> Option<LambdaPlan<'_>> {
    match lambda {
        Expr::Lambda { params, body, ..} if params.len() == 1 => {
            let param = params.first()?;
            let body = match body {
                LambdaBody::Expr(body) => StreamLambdaBody::Expr(body),
                LambdaBody::Block(block) if allows_void_block || block_returns_value(block) => {
                    StreamLambdaBody::Block(block)
                }
                LambdaBody::Block(_) => return None,
            };
            let access_names = crate::java_naming::source_binding_rust_names(
                stream_lambda_binding_source_names(&[param.source_name.as_str()], body),
            );
            Some(LambdaPlan {
                param_name: param.source_name.clone(),
                rust_param_name: access_names
                    .get(&param.source_name)
                    .cloned()
                    .unwrap_or_else(|| param.name.clone()),
                body,
            })
        }
        Expr::MethodReference {
            target,
            method,
            receiver,
         ..} => {
            let occupied = std::collections::HashSet::from([crate::parser::to_snake_case(target)]);
            let param = crate::java_naming::allocate_rust_ident("value", &occupied);
            Some(LambdaPlan {
                param_name: param.clone(),
                rust_param_name: param,
                body: StreamLambdaBody::MethodReference {
                    target,
                    method,
                    receiver: receiver.as_deref(),
                },
            })
        }
        _ => None,
    }
}

pub(crate) fn reduce_lambda_plan(lambda: &Expr) -> Option<ReduceLambdaPlan<'_>> {
    match lambda {
        Expr::Lambda { params, body, ..} if params.len() == 2 => {
            let body = match body {
                LambdaBody::Expr(body) => StreamLambdaBody::Expr(body),
                LambdaBody::Block(block) if block_returns_value(block) => {
                    StreamLambdaBody::Block(block)
                }
                LambdaBody::Block(_) => return None,
            };
            let param_sources = [
                params[0].source_name.as_str(),
                params[1].source_name.as_str(),
            ];
            let access_names = crate::java_naming::source_binding_rust_names(
                stream_lambda_binding_source_names(&param_sources, body),
            );
            Some(ReduceLambdaPlan {
                left_param_name: params[0].source_name.clone(),
                left_rust_param_name: access_names
                    .get(&params[0].source_name)
                    .cloned()
                    .unwrap_or_else(|| params[0].name.clone()),
                right_param_name: params[1].source_name.clone(),
                right_rust_param_name: access_names
                    .get(&params[1].source_name)
                    .cloned()
                    .unwrap_or_else(|| params[1].name.clone()),
                body,
            })
        }
        _ => None,
    }
}

fn stream_lambda_binding_source_names<'a>(
    params: &[&'a str],
    body: StreamLambdaBody<'a>,
) -> Vec<&'a str> {
    let mut source_names = params.to_vec();
    source_names.extend(
        body.prefix_statements()
            .iter()
            .filter_map(|stmt| match stmt {
                Stmt::VarDecl { source_name, .. } => Some(source_name.as_str()),
                _ => None,
            }),
    );
    source_names
}

fn block_returns_value(block: &Block) -> bool {
    matches!(block.statements.last(), Some(Stmt::Return(Some(_))))
}

fn infer_stream_lambda_output_shape(
    lambda: &LambdaPlan<'_>,
    input_shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> RustSlotShape {
    if let StreamLambdaBody::MethodReference { target, method, .. } = lambda.body {
        return infer_single_input_method_reference_output_shape_with_context(
            target,
            method,
            input_shape,
            env,
            facts,
        )
        .unwrap_or_else(|| input_shape.clone());
    }
    let Some(return_expr) = lambda.body.return_expr() else {
        return input_shape.clone();
    };
    let mut lambda_env = env.clone();
    lambda_env.insert_local(lambda.param_name.clone(), input_shape.java_ty.clone());
    insert_lambda_prefix_locals(lambda, &mut lambda_env, facts);
    let output_shape =
        infer_stream_lambda_body_shape_with_facts(return_expr, input_shape, &lambda_env, facts);
    if matches!(lambda.body, StreamLambdaBody::Block(block) if block_has_null_return(block)) {
        let mut nullable = output_shape.clone();
        nullable.java_ty = optional_java_type(output_shape.java_ty);
        nullable
    } else {
        output_shape
    }
}

fn block_has_null_return(block: &Block) -> bool {
    block.statements.iter().any(stmt_has_null_return)
}

fn stmt_has_null_return(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::Return(Some(Expr::Literal(crate::java_ir::Literal::Null))) => true,
        Stmt::If {
            then_block,
            else_block,
            ..
        } => {
            block_has_null_return(then_block)
                || else_block.as_ref().is_some_and(block_has_null_return)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => block_has_null_return(block),
        _ => false,
    }
}

fn is_non_null_filter_arg(expr: &Expr) -> bool {
    match expr {
        Expr::MethodReference { target, method, .. } => {
            crate::stdlib::canonical_external_receiver_type_key(target) == "Objects"
                && matches!(method.as_str(), "nonNull" | "non_null")
        }
        Expr::Lambda { params, body, ..} if params.len() == 1 => {
            let param_name = &params[0].name;
            let LambdaBody::Expr(expr) = body else {
                return false;
            };
            is_non_null_predicate_expr(expr, param_name)
        }
        _ => false,
    }
}

fn is_non_null_predicate_expr(expr: &Expr, param_name: &str) -> bool {
    if matches!(
        expr,
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Ne,
            left,
            right,
        } if is_param_and_null(left, right, param_name) || is_param_and_null(right, left, param_name)
    ) {
        return true;
    }
    matches!(
        expr,
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if args.len() == 1
            && matches!(args.first(), Some(Expr::Var(name, _)) if name == param_name)
            && matches!(name.as_str(), "nonNull" | "non_null")
            && matches!(receiver.as_ref(), Expr::Var(owner, _)
                if crate::stdlib::canonical_external_receiver_type_key(owner) == "Objects")
    )
}

fn is_param_and_null(left: &Expr, right: &Expr, param_name: &str) -> bool {
    matches!(left, Expr::Var(name, _) if name == param_name)
        && matches!(right, Expr::Literal(crate::java_ir::Literal::Null))
}

pub(crate) fn non_null_filter_output_shape(input_shape: &RustSlotShape) -> RustSlotShape {
    if let Some(element_ty) = input_shape.optional_element_type() {
        let mut output = input_shape.clone();
        output.java_ty = element_ty;
        output
    } else {
        input_shape.clone()
    }
}

fn flat_map_plan<'a>(
    expr: &'a Expr,
    input_shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<FlatMapPlan<'a>> {
    if let Expr::MethodReference { target, method, .. } = expr {
        if method != "stream" || !matches!(target.as_str(), "Collection" | "Iterable") {
            return None;
        }
        return Some(FlatMapPlan::CollectionStreamMethodReference {
            param_name: "item".to_string(),
        });
    }

    let lambda = lambda_plan(expr)?;
    if let Some(plan) = lambda_collection_stream_plan(lambda.clone(), input_shape, env, facts) {
        return Some(FlatMapPlan::LambdaCollectionStream(plan));
    }
    lambda_stream_chain_plan(lambda, input_shape, env, facts)
}

fn lambda_collection_stream_plan<'a>(
    lambda: LambdaPlan<'a>,
    input_shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<LambdaCollectionStreamPlan<'a>> {
    let Expr::Call {
        receiver: Some(source),
        name,
        args,
        ..
    } = lambda.body.return_expr()?
    else {
        return None;
    };
    if name != "stream" || !args.is_empty() {
        return None;
    }
    let iteration = if matches!(source.as_ref(), Expr::Var(name, _) if name == &lambda.param_name) {
        StreamSourceIteration::Borrowed
    } else {
        StreamSourceIteration::OwnedValue
    };
    let mut lambda_env = env.clone();
    lambda_env.insert_local(lambda.param_name.clone(), input_shape.java_ty.clone());
    Some(LambdaCollectionStreamPlan {
        lambda,
        source,
        optional_sequence: stream_source_is_optional_sequence(source, &lambda_env, facts),
        iteration,
    })
}

fn lambda_stream_chain_plan<'a>(
    lambda: LambdaPlan<'a>,
    input_shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<FlatMapPlan<'a>> {
    let return_expr = lambda.body.return_expr()?;
    let source_expr = receiver_source(return_expr)?;
    let mut lambda_env = env.clone();
    lambda_env.insert_local(lambda.param_name.clone(), input_shape.java_ty.clone());
    insert_lambda_prefix_locals(&lambda, &mut lambda_env, facts);
    let source_shape =
        infer_stream_source_element_shape_with_facts(source_expr, &lambda_env, facts)?;
    let (source, ops, output_shape) =
        collect_stream_chain(return_expr, source_shape, &lambda_env, facts)?;
    Some(FlatMapPlan::LambdaStreamChain {
        lambda,
        pipeline: Box::new(StreamSubPipeline {
            source: StreamSource {
                expr: source,
                optional_sequence: stream_source_is_optional_sequence(source, &lambda_env, facts),
                iteration: stream_source_iteration(source),
                range: receiver_source_spec(return_expr)?.range,
            },
            ops,
            source_element: StreamElement::new(infer_stream_source_element_shape_with_facts(
                source,
                &lambda_env,
                facts,
            )?),
            output_shape,
        }),
    })
}

fn insert_lambda_prefix_locals(lambda: &LambdaPlan<'_>, env: &mut TypeEnv, facts: &FactSet) {
    let StreamLambdaBody::Block(block) = lambda.body else {
        return;
    };
    for stmt in block
        .statements
        .iter()
        .take(block.statements.len().saturating_sub(1))
    {
        if let Stmt::VarDecl {
            ty,
            name,
            initializer,
            ..
        } = stmt
        {
            env.insert_local(
                name.clone(),
                stream_prefix_local_planning_type(ty, initializer.as_ref(), facts),
            );
        }
    }
}

fn stream_prefix_local_planning_type(
    declared_ty: &JavaType,
    initializer: Option<&Expr>,
    facts: &FactSet,
) -> JavaType {
    if crate::types::optional_element_type(declared_ty).is_some()
        || !java_type_is_stream_capable(declared_ty, facts)
    {
        return declared_ty.clone();
    }
    match initializer {
        Some(Expr::Literal(crate::java_ir::Literal::Null)) => {
            optional_java_type(declared_ty.clone())
        }
        Some(Expr::Call { .. }) => optional_java_type(declared_ty.clone()),
        _ => declared_ty.clone(),
    }
}

fn java_type_is_stream_capable(java_ty: &JavaType, facts: &FactSet) -> bool {
    crate::types::stream_element_type(java_ty).is_some()
        || crate::stream_shape::stream_source_capability_policy(java_ty, facts)
            .capability_element()
            .is_some()
}

fn infer_flat_map_output_shape(
    flat_map: &FlatMapPlan<'_>,
    input_shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    match flat_map {
        FlatMapPlan::CollectionStreamMethodReference { .. } => {
            sequence_element_type(&input_shape.java_ty)
                .map(|element_ty| iteration_element_shape(element_ty, facts))
        }
        FlatMapPlan::LambdaCollectionStream(plan) => {
            let mut lambda_env = env.clone();
            lambda_env.insert_local(plan.lambda.param_name.clone(), input_shape.java_ty.clone());
            infer_stream_source_element_shape_with_facts(plan.source, &lambda_env, facts)
                .map(|shape| stream_iteration_effective_element_shape(shape, plan.iteration))
        }
        FlatMapPlan::LambdaStreamChain { pipeline, .. } => Some(pipeline.output_shape.clone()),
    }
}

fn stream_iteration_effective_element_shape(
    shape: RustSlotShape,
    iteration: StreamSourceIteration,
) -> RustSlotShape {
    effective_stream_item_shape(&shape, matches!(iteration, StreamSourceIteration::Borrowed))
}

pub fn stream_terminal_actual(
    terminal: &StreamTerminal<'_>,
    element_shape: RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> LoweredType {
    match terminal {
        StreamTerminal::Sum => LoweredType::from_java(element_shape.java_ty.clone()),
        StreamTerminal::PrimitiveExtremum { .. } => {
            let primitive = match element_shape.java_ty {
                JavaType::Primitive(primitive) => primitive,
                _ => {
                    return LoweredType::from_java(JavaType::Unknown(
                        "non-primitive stream extremum".to_string(),
                    ));
                }
            };
            LoweredType::from_java(JavaType::Named {
                name: format!("java.util.{}", crate::stdlib::primitive_optional_name(primitive)
                    .unwrap_or("Optional")),
                args: Vec::new(),
            })
        }
        StreamTerminal::Count => LoweredType::from_java(JavaType::Primitive(PrimitiveType::Long)),
        StreamTerminal::ForEach(_) => LoweredType::from_java(JavaType::Void),
        StreamTerminal::Iterator => LoweredType::from_java(JavaType::Named {
            name: "Iterator".to_string(),
            args: vec![element_shape.java_ty.clone()],
        }),
        StreamTerminal::Reduce(reduce) => {
            LoweredType::from_java(crate::types::infer_expr_type(reduce.identity, env))
        }
        StreamTerminal::Collect(JavaCollectionKind::List) => stream_collect_actual(element_shape),
        StreamTerminal::Collect(
            kind @ (JavaCollectionKind::Set
            | JavaCollectionKind::SortedSet
            | JavaCollectionKind::InsertionOrderedSet),
        ) => LoweredType::collected_set_kind_from_element_shape(element_shape, *kind),
        StreamTerminal::Collect(JavaCollectionKind::Map)
        | StreamTerminal::Collect(JavaCollectionKind::SortedMap)
        | StreamTerminal::Collect(JavaCollectionKind::InsertionOrderedMap) => {
            LoweredType::from_java(JavaType::Unknown("stream_collect_map".to_string()))
        }
        StreamTerminal::CollectToMap { key, value } => {
            let key_shape = infer_terminal_lambda_output_shape(key, &element_shape, env, facts);
            let value_shape = infer_terminal_lambda_output_shape(value, &element_shape, env, facts);
            LoweredType::from_java(JavaType::Named {
                name: "Map".to_string(),
                args: vec![key_shape.java_ty, value_shape.java_ty],
            })
        }
        StreamTerminal::Join { .. } => LoweredType::from_java(JavaType::String),
        StreamTerminal::ToArray => stream_collect_actual(element_shape),
        StreamTerminal::FindFirst => LoweredType::Slot(Box::new(stream_find_first_result_shape(element_shape))),
        StreamTerminal::ComparatorExtremum { .. } => LoweredType::Slot(Box::new(stream_reference_extremum_result_shape_with_context(element_shape, env, facts))),
        StreamTerminal::AnyMatch(_) | StreamTerminal::AllMatch(_) => {
            LoweredType::from_java(JavaType::Primitive(PrimitiveType::Boolean))
        }
    }
}

/// Reference extrema retain the exact selected element carrier, never OptionalInt.
pub(crate) fn stream_reference_extremum_result_shape_with_context(
    mut element: RustSlotShape, env: &TypeEnv, facts: &FactSet,
) -> RustSlotShape {
    // The actual element can be boxed while a fused mapper is scalarized.
    // Both still have the selected Java wrapper TYPE. Only an authenticated
    // current TYPE frame can expand a short descriptor; value identifiers do
    // not shadow this namespace. No physical payload is changed here.
    let canonical = (|| {
        let JavaType::Named { name, args } = element.nominal_java_type() else { return None; };
        if !args.is_empty() || name.contains('.') || env.is_type_parameter_name(name)
            || env.local_type_prefix_blocks(name)
        { return None; }
        let primitive = match name.as_str() {
            "Byte" => PrimitiveType::Byte, "Short" => PrimitiveType::Short,
            "Integer" => PrimitiveType::Int, "Long" => PrimitiveType::Long,
            "Float" => PrimitiveType::Float, "Double" => PrimitiveType::Double,
            _ => return None,
        };
        let canonical = crate::java_number_plan::numeric_wrapper_java_type(primitive)?;
        let JavaType::Named { name: qualified, .. } = &canonical else { return None; };
        let scope = env.scoped_type_prefix_bindings()?;
        match scope.get(name) {
            Some(Some(owner)) if owner == qualified && !scope.is_source_owner(owner) => {},
            None => {}, // This current frame has no TYPE overriding java.lang.
            _ => return None,
        }
        if env.static_type_alias(name).is_some_and(|owner| owner != qualified)
            || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
            || crate::conversion_plan::native_boxed_numeric_default_owner(&canonical, facts) != Some(primitive)
        { return None; }
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        let short = JavaType::Named { name: name.clone(), args: vec![] };
        if crate::native_jdk_string::replacement_backend_selected(name, &effective)
            || effective.type_capability_overrides_for(&short).any(|row|
                matches!(row.provenance, crate::facts::FactProvenance::UserOverride
                    | crate::facts::FactProvenance::ExternalLibraryPack))
            || facts.hierarchy_overrides.iter().any(|row| row.type_name == *name
                && matches!(row.provenance, crate::facts::FactProvenance::UserOverride
                    | crate::facts::FactProvenance::ExternalLibraryPack))
        { return None; }
        Some(canonical)
    })();
    if let Some(canonical) = canonical { element.retain_nominal_java_type(&canonical); }
    stream_reference_extremum_result_shape(element)
}

/// Context-free primitive boxing remains language-owned; a named short type
/// keeps its descriptor until a caller supplies the current TYPE/backend proof.
pub(crate) fn stream_reference_extremum_result_shape(mut element: RustSlotShape) -> RustSlotShape {
    // Reference Stream's generic result boxes a primitive mapper result in the
    // Java descriptor even when its selected physical slot stays scalar.
    if let JavaType::Primitive(primitive) = crate::types::without_nullable(element.nominal_java_type()) {
        let nominal = crate::java_number_plan::numeric_wrapper_java_type(*primitive)
            .or_else(|| match primitive {
                PrimitiveType::Boolean => Some(JavaType::Named { name: "java.lang.Boolean".into(), args: vec![] }),
                PrimitiveType::Char => Some(JavaType::Named { name: "java.lang.Character".into(), args: vec![] }),
                _ => None,
            });
        if let Some(nominal) = nominal { element.retain_nominal_java_type(&nominal); }
    }
    if let Some(required) = crate::types::nullable_element_type(&element.java_ty) {
        element.java_ty = required;
    }
    element.ownership = crate::slot_shape::OwnershipShape::Owned;
    element.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    crate::expr_shape::native_cursor_shape_with_element("java.util.Optional", element)
}

/// A terminal returns a required genuine Optional object, including for an
/// empty stream. A selected Java-null element throws instead of becoming empty.
pub(crate) fn stream_find_first_result_shape(mut element: RustSlotShape) -> RustSlotShape {
    // The nominal stream element distinguishes IntStream from Stream<Integer>
    // even when a physical representation uses the same Rust scalar.
    if let JavaType::Primitive(primitive) = crate::types::without_nullable(element.nominal_java_type())
        && let Some(owner) = crate::stdlib::primitive_optional_name(*primitive)
    {
        let mut result = RustSlotShape::for_storage(JavaType::Named {
            name: format!("java.util.{owner}"), args: Vec::new(),
        });
        result.ownership = crate::slot_shape::OwnershipShape::Owned;
        result.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        return result;
    }
    if let Some(required) = crate::types::nullable_element_type(&element.java_ty) {
        element.java_ty = required;
    }
    element.ownership = crate::slot_shape::OwnershipShape::Owned;
    element.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    crate::expr_shape::native_cursor_shape_with_element("java.util.Optional", element)
}

fn infer_terminal_lambda_output_shape(
    lambda: &LambdaPlan<'_>,
    element_shape: &RustSlotShape,
    _env: &TypeEnv,
    _facts: &FactSet,
) -> RustSlotShape {
    if let StreamLambdaBody::MethodReference { target, method, .. } = lambda.body {
        return infer_single_input_method_reference_output_shape_with_context(
            target,
            method,
            element_shape,
            _env,
            _facts,
        )
        .unwrap_or_else(|| element_shape.clone());
    }
    let Some(return_expr) = lambda.body.return_expr() else {
        return element_shape.clone();
    };
    let mut lambda_env = ShapeEnv::new();
    lambda_env.insert_local_shape(lambda.param_name.clone(), element_shape.clone());
    infer_expr_shape_with_context(return_expr, &lambda_env, ExprShapeContext::default())
}

pub fn stream_collect_actual(element_shape: RustSlotShape) -> LoweredType {
    LoweredType::collected_sequence_from_element_shape(element_shape)
}

#[cfg(test)]
mod collector_tests {
    use super::*;

    #[test]
    fn stream_consumers_accept_void_blocks_without_weakening_value_callbacks() {
        let mut env = TypeEnv::new();
        env.insert_local(
            "values",
            JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))),
        );
        let facts = FactSet::default();
        let consumer = crate::parser::parse_expr(
            "Arrays.stream(values).forEach(value -> { consume(value); })",
        );
        let plan = build_stream_plan(&consumer, &env, &facts).expect("void consumer");
        assert!(matches!(plan.terminal(), StreamTerminal::ForEach(_)));
        let mut callbacks = 0;
        plan.visit_consumed_callbacks(&mut |_, _| callbacks += 1);
        assert_eq!(callbacks, 1);
        let invalid_map = crate::parser::parse_expr(
            "Arrays.stream(values).map(value -> { consume(value); }).count()",
        );
        assert!(build_stream_plan(&invalid_map, &env, &facts).is_none());
    }

    #[test]
    fn reference_array_callback_contract_is_nullable_even_when_execution_is_deferred() {
        let call = |receiver: Expr, name: &str, args: Vec<Expr>| Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(receiver)),
            name: name.to_string(),
            args,
            resolved: None,
        };
        let source = call(
            Expr::Var("Arrays".to_string(), Default::default()),
            "stream",
            vec![Expr::Var("values".to_string(), Default::default())],
        );
        let mapped = call(
            source,
            "map",
            vec![Expr::MethodReference { origin: Default::default(),
                target: "String".to_string(),
                method: "trim".to_string(),
                receiver: None,
            }],
        );
        let expr = call(mapped, "iterator", Vec::new());
        let mut env = TypeEnv::new();
        env.insert_local(
            "values".to_string(),
            JavaType::Array(Box::new(JavaType::String)),
        );
        let facts = FactSet::default();
        let plan = build_stream_plan(&expr, &env, &facts).expect("deferred stream");
        assert_eq!(
            plan.source_element().shape().optional_element_type(),
            Some(JavaType::String)
        );
        let mut contracts = 0;
        plan.visit_callbacks(&mut |_, input| {
            assert_eq!(input.optional_element_type(), Some(JavaType::String));
            contracts += 1;
        });
        let mut invoked = 0;
        plan.visit_consumed_callbacks(&mut |_, _| invoked += 1);
        assert_eq!((contracts, invoked), (1, 0));
    }

    #[test]
    fn queue_suppliers_are_not_reclassified_as_list_collectors() {
        let (mut collector, facts) = collector_call(
            r#"
import java.util.*;
import java.util.stream.Collectors;
class Use {
    Collection<String> run(List<String> values) {
        return values.stream().collect(Collectors.toCollection(ArrayDeque::new));
    }
}
"#,
        );
        let env = TypeEnv::new();
        assert!(stream_collect_terminal(&collector, &env, &facts).is_none());
        let Expr::Call { args, .. } = &mut collector else {
            unreachable!()
        };
        let Expr::MethodReference { target, .. } = &mut args[0] else {
            unreachable!()
        };
        *target = "java.util.LinkedList".into();
        assert!(matches!(
            stream_collect_terminal(&collector, &env, &facts),
            Some(StreamTerminal::Collect(JavaCollectionKind::List))
        ));
    }

    fn collector_call(source: &str) -> (Expr, FactSet) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let owner = resolved
            .program
            .types
            .iter()
            .find(|ty| ty.name == "Use")
            .unwrap();
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::Return(Some(Expr::Call { args, .. })) =
            &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("expected a stream collect return");
        };
        (args[0].clone(), resolved.facts)
    }

    #[test]
    fn source_collectors_owner_is_not_a_builtin_terminal() {
        let (mut collector, facts) = collector_call(
            r#"
import java.util.List;
import java.util.stream.Collector;
class Collectors {
    static <T> Collector<T, ?, List<T>> toList() {
        return java.util.stream.Collectors.toList();
    }
}
class Use {
    List<String> run(List<String> values) {
        return values.stream().collect(Collectors.toList());
    }
}
"#,
        );
        let env = TypeEnv::new();
        assert!(stream_collect_terminal(&collector, &env, &facts).is_none());
        let Expr::Call { receiver, .. } = &mut collector else {
            unreachable!()
        };
        *receiver = Some(Box::new(Expr::Var(
            "java.util.stream.Collectors".to_string(), Default::default(),
        )));
        assert!(matches!(
            stream_collect_terminal(&collector, &env, &facts),
            Some(StreamTerminal::Collect(JavaCollectionKind::List))
        ));
    }

    #[test]
    fn source_collection_constructor_is_not_replaced_by_a_native_collector() {
        let (mut collector, facts) = collector_call(
            r#"
import java.util.List;
import java.util.stream.Collectors;
class ArrayList<T> extends java.util.ArrayList<T> {}
class Use {
    List<String> run(List<String> values) {
        return values.stream().collect(Collectors.toCollection(ArrayList::new));
    }
}
"#,
        );
        let env = TypeEnv::new();
        assert!(stream_collect_terminal(&collector, &env, &facts).is_none());
        let Expr::Call { args, .. } = &mut collector else {
            unreachable!()
        };
        let Expr::MethodReference { target, .. } = &mut args[0] else {
            unreachable!()
        };
        *target = "java.util.ArrayList".to_string();
        assert!(matches!(
            stream_collect_terminal(&collector, &env, &facts),
            Some(StreamTerminal::Collect(JavaCollectionKind::List))
        ));
    }
}

#[cfg(test)]
mod nullable_native_optional_terminal_contracts {
    use super::*;
    #[test]
    fn native_optional_find_first_primitive_owners_keep_boxed_generic_control() {
        for (primitive, owner) in [
            (PrimitiveType::Int, "java.util.OptionalInt"),
            (PrimitiveType::Long, "java.util.OptionalLong"),
            (PrimitiveType::Double, "java.util.OptionalDouble"),
        ] {
            let result = stream_find_first_result_shape(RustSlotShape::for_storage(JavaType::Primitive(primitive)));
            assert_eq!(result.java_ty, JavaType::Named { name: owner.into(), args: vec![] });
            assert_eq!(result.nominal_java_type(), &result.java_ty);
            assert_eq!(crate::stdlib::canonical_native_optional_payload_type(&result.java_ty, &FactSet::default()),
                Some(JavaType::Primitive(primitive)));
            assert_eq!(result.ownership, crate::slot_shape::OwnershipShape::Owned);
        }
        let boxed = crate::parser::parse_hierarchy_type("java.lang.Integer");
        let result = stream_find_first_result_shape(RustSlotShape::for_storage(boxed.clone()));
        assert_eq!(result.java_ty, JavaType::Named { name: "java.util.Optional".into(), args: vec![boxed.clone()] });
        // A nominal boxed stream remains generic even if an implementation
        // chooses a scalar for this particular physical producer.
        let mut scalar = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
        scalar.retain_nominal_java_type(&boxed);
        let result = stream_find_first_result_shape(scalar);
        assert_eq!(result.nominal_java_type(), &JavaType::Named {
            name: "java.util.Optional".into(), args: vec![boxed],
        });
    }

    #[test]
    fn native_optional_find_first_has_required_container_and_required_selected_payload() {
        let nominal = crate::parser::parse_hierarchy_type("java.util.Optional<String>");
        let mut item = RustSlotShape::for_storage(crate::types::nullable_java_type(nominal.clone()));
        item.retain_nominal_java_type(&nominal);
        let result = stream_find_first_result_shape(item);
        assert_eq!(result.java_ty, JavaType::Named { name: "java.util.Optional".into(), args: vec![nominal.clone()] });
        assert_eq!(result.nominal_java_type(), &JavaType::Named { name: "java.util.Optional".into(), args: vec![nominal] });
        assert!(crate::types::nullable_element_type(&result.java_ty).is_none());
    }
}

/// Equality domain for primitive integral streams. In particular, neither
/// boxed Object equality nor floating NaN/signed-zero equality is admitted.
pub(crate) fn integral_stream_element(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(PrimitiveType::Int | PrimitiveType::Long))
}

/// The native functional interface of an owned intermediate stream stage.
/// The caller separately proves the receiver is not a parsed source lookalike.
/// Derive primitive specialization from the stream owner, not its item's
/// possibly-unboxed physical representation.
pub(crate) fn owned_stream_stage_callback_type(
    method: &str, receiver: &JavaType, output: &JavaType,
) -> Option<JavaType> {
    let receiver = crate::types::without_nullable(receiver);
    let JavaType::Named { name, .. } = receiver else { return None; };
    let key = crate::stdlib::canonical_external_receiver_type_key(name);
    let primitive = crate::stdlib::primitive_stream_payload(name);
    if key != "Stream" && primitive.is_none() { return None; }
    let input = crate::types::stream_element_type(receiver)?;
    if (method == "filter" && &input != output)
        || (method == "map" && primitive.is_some_and(|p| output != &JavaType::Primitive(p))) {
        return None;
    }
    let prefix = |p| match p {
        PrimitiveType::Int => Some("Int"), PrimitiveType::Long => Some("Long"),
        PrimitiveType::Double => Some("Double"), _ => None,
    };
    let (suffix, args) = match method {
        "filter" => (match primitive { Some(p) => format!("{}Predicate", prefix(p)?), None => "Predicate".into() },
            if primitive.is_some() { vec![] } else { vec![input] }),
        "map" => (match primitive { Some(p) => format!("{}UnaryOperator", prefix(p)?), None => "Function".into() },
            if primitive.is_some() { vec![] } else { vec![input, output.clone()] }),
        "mapToInt" | "map_to_int" | "mapToLong" | "map_to_long" | "mapToDouble" | "map_to_double" => {
            let target = match method { "mapToInt" | "map_to_int" => PrimitiveType::Int,
                "mapToLong" | "map_to_long" => PrimitiveType::Long, _ => PrimitiveType::Double };
            if output != &JavaType::Primitive(target) || primitive == Some(target) { return None; }
            match primitive {
                Some(p) => (format!("{}To{}Function", prefix(p)?, prefix(target)?), vec![]),
                None => (format!("To{}Function", prefix(target)?), vec![input]),
            }
        },
        _ => return None,
    };
    Some(JavaType::Named { name: format!("java.util.function.{suffix}"), args })
}

#[cfg(test)]
mod owned_primitive_stream_plan_contracts {
    use super::*;
    #[test]
    fn primitive_stage_uses_specialized_descriptor_and_preserves_object_input() {
        let parse = crate::parser::parse_hierarchy_type;
        let long = JavaType::Primitive(PrimitiveType::Long);
        assert_eq!(owned_stream_stage_callback_type("mapToLong", &parse("java.util.stream.DoubleStream"), &long),
            Some(parse("java.util.function.DoubleToLongFunction")));
        assert_eq!(owned_stream_stage_callback_type("mapToLong", &parse("java.util.stream.Stream<Thing>"), &long),
            Some(parse("java.util.function.ToLongFunction<Thing>")));
        assert_eq!(owned_stream_stage_callback_type("map", &parse("java.util.stream.LongStream"), &long),
            Some(parse("java.util.function.LongUnaryOperator")));
        assert!(owned_stream_stage_callback_type("map", &parse("java.util.stream.LongStream"), &JavaType::Primitive(PrimitiveType::Int)).is_none());
        assert!(owned_stream_stage_callback_type("filter", &parse("java.util.stream.DoubleStream"), &long).is_none());
        let doubles = parse("java.util.stream.DoubleStream");
        let longs = parse("java.util.stream.LongStream");
        assert_eq!(crate::stdlib::known_external_method_return_type_for_receiver(Some(&doubles), "mapToLong", 1), Some(longs.clone()));
        assert_eq!(crate::stdlib::known_external_method_return_type_for_receiver(Some(&longs), "distinct", 0), Some(longs));
        assert!(owned_stream_stage_callback_type("mapToLong", &parse("Thing"), &long).is_none());
        assert!(owned_stream_stage_callback_type("mapToLong", &parse("java.util.stream.DoubleStream"), &JavaType::Primitive(PrimitiveType::Int)).is_none());
    }
    #[test]
    fn array_distinct_has_integral_domain_and_keeps_following_operations() {
        let facts = FactSet::default();
        for (primitive, admitted) in [(PrimitiveType::Long,true),(PrimitiveType::Int,true),(PrimitiveType::Double,false)] {
            let mut env = TypeEnv::new(); env.insert_local("values", JavaType::Array(Box::new(JavaType::Primitive(primitive))));
            let expr = crate::parser::parse_expr("Arrays.stream(values).distinct().map(x -> x + 1).count()");
            let plan = build_stream_plan(&expr, &env, &facts);
            assert_eq!(plan.is_some(), admitted);
            if let Some(plan) = plan { assert!(matches!(plan.ops(), [StreamOp::IntegralDistinct, StreamOp::MapToPrimitive{..}])); }
        }
    }
    #[test]
    fn primitive_to_array_receipt_comes_from_java_owner_not_scalar_item_or_target() {
        let facts = FactSet::default();
        let mut env = TypeEnv::new();
        for (owner, primitive) in [("IntStream", PrimitiveType::Int), ("LongStream", PrimitiveType::Long), ("DoubleStream", PrimitiveType::Double)] {
            env.insert_local("source", crate::parser::parse_hierarchy_type(&format!("java.util.stream.{owner}")));
            let call = crate::parser::parse_expr("source.toArray()");
            let expected = JavaType::Array(Box::new(JavaType::Primitive(primitive)));
            assert_eq!(fresh_primitive_stream_array_result_shape(&call, &env, &facts).unwrap().java_ty, expected);
            let plan = build_stream_plan(&call, &env, &facts).unwrap();
            assert_eq!(plan.fresh_primitive_array_result().unwrap().java_ty, expected);
        }
        env.insert_local("source", crate::parser::parse_hierarchy_type("java.util.stream.LongStream"));
        let mut stale = crate::parser::parse_expr("source.toArray()");
        if let Expr::Call { resolved, .. } = &mut stale {
            *resolved = Some(crate::java_ir::ResolvedCall { invocation: None, type_args: vec![], declaring_type: "java.util.stream.DoubleStream".into(), rust_name: "to_array".into(), kind: crate::java_ir::CallKind::Instance, return_type: JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Double))), arg_target_types: vec![], arg_coercions: vec![] });
        }
        assert!(fresh_primitive_stream_array_result_shape(&stale, &env, &facts).is_none(), "stale selected descriptor cannot inherit the receiver's component");
        env.insert_local("source", crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"));
        assert!(fresh_primitive_stream_array_result_shape(&crate::parser::parse_expr("source.toArray()"), &env, &facts).is_none(), "Object[] cannot be inferred from physical scalar Integer payload");
        let reference_call = crate::parser::parse_expr("source.toArray()");
        let reference_plan = build_stream_plan(&reference_call, &env, &facts).unwrap();
        assert!(reference_plan.reference_array_is_unsupported());
        let rejected = crate::stream_lowering::render_stream_plan_with_context(&reference_plan,
            crate::rust_ir::RustExpr::Var("source".into()), crate::stream_lowering::StreamRenderContext::empty()).unwrap();
        let rejected = crate::emit::emit_expr(&rejected.into_expr());
        assert!(rejected.contains("compile_error!") && !rejected.contains("collect") && !rejected.contains("to_array_result"), "Object[] must remain visibly unsupported: {rejected}");
        let mut generic_call = reference_call.clone();
        if let Expr::Call { resolved, .. } = &mut generic_call {
            *resolved = Some(crate::java_ir::ResolvedCall { invocation: None, type_args: vec![], declaring_type: "java.util.stream.Stream".into(), rust_name: "to_array".into(), kind: crate::java_ir::CallKind::Instance, return_type: JavaType::Array(Box::new(JavaType::Named { name: "java.lang.Object".into(), args: vec![] })), arg_target_types: vec![], arg_coercions: vec![] });
        }
        env.insert_local("source", crate::parser::parse_hierarchy_type("T"));
        assert!(native_reference_stream_array_is_unsupported(&generic_call, &env, &facts), "selected Object[] descriptor remains unsupported through a generic receiver");
        env.insert_local("source", crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"));
        assert!(fresh_primitive_stream_array_result_shape(&crate::parser::parse_expr("source.toArray(Integer[]::new)"), &env, &facts).is_none(), "generator overload needs its own descriptor");
        env.insert_local("source", crate::parser::parse_hierarchy_type("java.util.Optional<java.util.stream.LongStream>"));
        assert!(fresh_primitive_stream_array_result_shape(&crate::parser::parse_expr("source.toArray()"), &env, &facts).is_none(), "Optional is not a nullable stream receiver");
        let parsed = crate::parser::parse_java_source("class LongStream { long[] toArray() { return null; } }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        env.insert_local("source", crate::parser::parse_hierarchy_type("LongStream"));
        assert!(fresh_primitive_stream_array_result_shape(&crate::parser::parse_expr("source.toArray()"), &env, &resolved.facts).is_none(), "source spelling does not prove native allocation");
    }
    #[test]
    fn parsed_source_arrays_spelling_never_erases_the_factory_body() {
        let parsed = crate::parser::parse_java_source("class Arrays { static java.util.stream.LongStream stream(long[] a) { return null; } } class Caller { static long check(long[] values) { return Arrays.stream(values).distinct().count(); } }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics.clone());
        let env = TypeEnv::new();
        let expression = crate::parser::parse_expr("Arrays.stream(values).distinct()");
        let source = receiver_source_spec(&expression).expect("candidate native-shaped factory cut");
        assert!(stream_chain_has_source_operation(&expression, source.expr, &env, &resolved.facts));
        assert!(!stream_chain_has_source_operation(&expression, source.expr, &env, &FactSet::default()));
        let caller = resolved.program.types.iter().find(|owner| owner.name == "Caller").unwrap();
        let method = caller.members.iter().find_map(|member| match member { crate::java_ir::Member::Method(method) => Some(method), _ => None }).unwrap();
        let Stmt::Return(Some(terminal)) = &method.body.as_ref().unwrap().statements[0] else { panic!("actual source terminal"); };
        let mut env = TypeEnv::new(); env.insert_local("values", JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Long))));
        let plan = build_stream_plan(terminal, &env, &resolved.facts).expect("returned native stream is consumed normally");
        let Expr::Call { receiver: Some(root), .. } = terminal else { panic!("terminal"); };
        assert_eq!(plan.source().expr(), root.as_ref(), "complete source factory remains executable");
        assert!(plan.ops().is_empty());
    }

}

pub(crate) fn native_integral_stream_type(ty: &JavaType) -> bool {
    matches!(crate::types::without_nullable(ty), JavaType::Named { name, .. }
        if matches!(crate::stdlib::primitive_stream_payload(name), Some(PrimitiveType::Int | PrimitiveType::Long)))
}
