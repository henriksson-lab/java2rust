//! Observational original-attributed diagnostics, never native acceptance.
use super::*;

#[test]
fn prepared_native_spliterator_local_reports_storage_and_conversion() {
    let source = r#"
import java.util.Spliterator;
import java.util.function.IntConsumer;
class Bounds {
    long position;
    long fence;
    Bounds(long fence) { this.fence = fence; }
}
class Cursor extends Bounds implements Spliterator.OfInt {
    Cursor(long fence) { super(fence); }
    public long estimateSize() { return fence - position; }
    public int characteristics() { return Spliterator.SIZED | Spliterator.SUBSIZED; }
    public Spliterator.OfInt trySplit() { return null; }
    public boolean tryAdvance(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        if (position >= fence) return false;
        position++;
        action.accept(7);
        return true;
    }
    public void forEachRemaining(IntConsumer action) {
        java.util.Objects.requireNonNull(action);
        while (position < fence) { position++; action.accept(7); }
    }
}
class Probe {
    static long run() {
        Spliterator.OfInt cursor = new Cursor(2);
        return cursor.estimateSize();
    }
}
"#;
    let batch =
        native_path_original_contracts::prepared_original_batch(vec![("Probe.java", source)]);
    let (ctx, env, method) =
        native_path_original_contracts::prepared_batch_method(batch, "Probe", "run");
    let owner = find_context_type_decl_by_erased_name(ctx, "Probe").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    eprintln!("RNG_NATIVE_ORIGINAL_BODY:{:?}", method.body);
    for local in signature.locals() {
        eprintln!("RNG_NATIVE_LOCAL:{}:{:?}", local.name(), local.shape());
    }
    let Stmt::VarDecl {
        initializer: Some(expr),
        ..
    } = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual original cursor birth")
    };
    eprintln!(
        "RNG_NATIVE_BIRTH:{}",
        emit::emit_expr(&lower_expr(expr, &env, ctx))
    );
}

/// The launcher must pin/hash-bookend the complete failed baseline's staged
/// nine-file tree. Never silently substitute another source set or skip it.
#[test]
#[ignore = "requires separately guarded complete RNG stream observer inputs"]
fn pinned_rng_reference_factory_reports_selected_contract() {
    let root = std::path::PathBuf::from(
        std::env::var("RNG_STREAM_DIAGNOSTIC_SOURCE_ROOT").expect("explicit guarded source root"),
    );
    fn collect(root: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, paths);
            } else if path.extension().is_some_and(|ext| ext == "java") {
                paths.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    collect(&root, &mut paths);
    paths.sort();
    assert_eq!(paths.len(), 9, "full8 plus exact stream observer required");
    assert!(
        paths
            .iter()
            .any(|path| path.file_name().unwrap() == "ClientApiStreamOracle.java")
    );
    let inputs = paths
        .iter()
        .map(|path| {
            (
                path.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                std::fs::read_to_string(path).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let rows = inputs
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let rust = publication_test_lower_owner(
        rows,
        "org.apache.commons.rng.SplittableUniformRandomProvider",
        "splits",
        "org.apache.commons.rng.SplittableUniformRandomProvider",
    );
    eprintln!("RNG_REFERENCE_FACTORY_RENDERED_BYTES:{}", rust.len());
}

/// Inspect the actual producer/target seam, rather than inferring success
/// from a declared local type or a selected consumer call.
#[test]
#[ignore = "requires separately guarded complete RNG stream observer inputs"]
fn pinned_rng_reference_cursor_requires_producer_target_agreement() {
    let root = std::path::PathBuf::from(
        std::env::var("RNG_STREAM_DIAGNOSTIC_SOURCE_ROOT").expect("explicit guarded source root"),
    );
    fn collect(root: &std::path::Path, paths: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            assert!(!entry.file_type().unwrap().is_symlink());
            let path = entry.path();
            if path.is_dir() {
                collect(&path, paths);
            } else if path.extension().is_some_and(|ext| ext == "java") {
                paths.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    collect(&root, &mut paths);
    paths.sort();
    assert_eq!(
        paths.len(),
        9,
        "complete RNG8 plus original observer required"
    );
    let inputs = paths
        .iter()
        .map(|path| {
            (
                path.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                std::fs::read_to_string(path).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let prepared = native_path_original_contracts::prepared_original_batch(
        inputs
            .iter()
            .map(|(path, source)| (path.as_str(), source.as_str()))
            .collect(),
    );
    let (ctx, _, method) = native_path_original_contracts::prepared_batch_method(
        prepared,
        "org.apache.commons.rng.ClientApiStreamOracle",
        "cursor_metadata",
    );
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature
        .locals()
        .iter()
        .find(|local| local.name() == "refs")
        .expect("actual original reference cursor storage")
        .shape();
    let provider = ctx.support_local_type_program.types.iter()
        .flat_map(type_decl_and_nested_types)
        .find(|ty| ty.source_names.as_ref().is_some_and(|names|
            names.canonical == "org.apache.commons.rng.UniformRandomProviderSupport.ProviderSplitsSpliterator"))
        .expect("actual original reference cursor producer");
    eprintln!(
        "RNG_REFERENCE_TARGET slot={target:?} rust={:?}",
        rust_type_for_slot_with_facts_and_representations(target, ctx.facts, ctx.representations)
    );
    if let Some(contract) = source_native_spliterator_view_contract(provider, ctx) {
        eprintln!(
            "RNG_REFERENCE_PRODUCER managed={} item={:?} action={:?} comparator={:?} view={:?}",
            contract.managed, contract.item, contract.action, contract.comparator, contract.view
        );
    } else {
        eprintln!("RNG_REFERENCE_PRODUCER contract=unavailable");
    }
    let adapted = lower_source_spliterator_implementor_adapter(
        &RustExpr::Var("__diagnostic_source_owner".into()),
        &provider.name,
        target,
        ctx,
    );
    assert!(
        adapted.is_some(),
        "original reference cursor producer must inhabit its actual native target"
    );
    for (path, (_, source)) in paths.iter().zip(&inputs) {
        assert_eq!(
            std::fs::read(path).unwrap(),
            source.as_bytes(),
            "guarded input changed"
        );
    }
}

#[test]
fn source_object_cursor_birth_preserves_nullable_item_and_public_read_action() {
    let source = r#"
import java.util.Spliterator;
import java.util.function.Consumer;
interface Item { int value(); }
class Cell implements Item { public int value() { return 7; } }
class Cursor implements Spliterator<Item> {
    Item item;
    int remaining;
    Cursor(Item item) { this.item=item; remaining=1; }
    public boolean tryAdvance(Consumer<? super Item> action) {
        java.util.Objects.requireNonNull(action);
        if (remaining==0) return false;
        remaining=0; action.accept(item); return true;
    }
    public void forEachRemaining(Consumer<? super Item> action) {
        java.util.Objects.requireNonNull(action);
        while (remaining>0) { remaining=0; action.accept(item); }
    }
    public Spliterator<Item> trySplit() { return null; }
    public long estimateSize() { return remaining; }
    public int characteristics() { return Spliterator.SIZED; }
}
class Probe {
    static Spliterator<Item> relay(Spliterator<Item> value) { return value; }
    static long run() {
        Item retained=new Cell();
        retained.value();
        Spliterator<Item> cursor=new Cursor(null);
        Spliterator<Item> alias=relay(cursor);
        return alias.estimateSize();
    }
}
"#;
    let batch =
        native_path_original_contracts::prepared_original_batch(vec![("Probe.java", source)]);
    let (ctx, _, method) =
        native_path_original_contracts::prepared_batch_method(batch, "Probe", "run");
    let owner = find_context_type_decl_by_erased_name(ctx, "Probe").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature
        .locals()
        .iter()
        .find(|local| local.name() == "cursor")
        .unwrap()
        .shape();
    let relay = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "relay" => Some(method),
            _ => None,
        })
        .unwrap();
    let relay_signature = ctx.signatures.required_method_signature(owner, relay);
    let alias = signature
        .locals()
        .iter()
        .find(|local| local.name() == "alias")
        .unwrap()
        .shape();
    for slot in [
        alias,
        relay_signature.params().first().unwrap().shape(),
        relay_signature.return_shape().unwrap(),
    ] {
        let item = crate::shape_projection::native_collection_stored_child_shape(
            slot,
            0,
            ctx.facts,
            ctx.representations,
        )
        .expect("stored alias, SOURCE argument and SOURCE return preserve native Item");
        assert!(
            item.optional_element_type().is_some(),
            "nullable producer Item must cross the complete call path: {slot:?}"
        );
    }
    let item = crate::shape_projection::native_collection_stored_child_shape(
        target,
        0,
        ctx.facts,
        ctx.representations,
    )
    .expect("actual native reference cursor Item slot");
    assert!(
        item.optional_element_type().is_some(),
        "Java cursor can produce null: {item:?}"
    );
    assert!(
        !matches!(target.view, ViewShape::SourceSpliteratorWrite(_)),
        "public target must retain READ Action"
    );
    let adapted = lower_source_spliterator_implementor_adapter(
        &function_call_projection(RustExpr::raw_leaf("make_original_cursor"), vec![]),
        "Cursor",
        target,
        ctx,
    )
    .expect("positively original-backed source cursor has a complete public READ conversion");
    let emitted = emit::emit_expr(&adapted);
    assert!(emitted.contains("::from_provider("), "{emitted}");
    assert_eq!(
        emitted.matches("make_original_cursor()").count(),
        1,
        "effectful source expression must be evaluated exactly once: {emitted}"
    );
    let mut wrong_domain = target.clone();
    wrong_domain.native_allocation =
        crate::storage_strategy::StoragePlacement::new(true, true, true);
    assert!(
        lower_source_spliterator_implementor_adapter(
            &RustExpr::Var("original_source_cursor".into()),
            "Cursor",
            &wrong_domain,
            ctx,
        )
        .is_none(),
        "local source cannot acquire a synchronized public carrier"
    );
}

#[test]
fn source_managed_cursor_birth_projects_the_actual_write_action_to_public_read() {
    let source = format!(
        "{}\n{}",
        include_str!("../tests/fixtures/KnownManagedFactoryProbe.java"),
        r#"
class DirectProbe {
    static long run() {
        FactoryItem item=new FactoryCell(7);
        item.value();
        KnownManagedFactoryProbe.make(0,null);
        Spliterator<FactoryItem> cursor=new FactoryCursor(0,1,item);
        return cursor.estimateSize();
    }
}
"#
    );
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "KnownManagedFactoryProbe.java",
        &source,
    )]);
    let (ctx, _, method) =
        native_path_original_contracts::prepared_batch_method(batch, "DirectProbe", "run");
    let owner = find_context_type_decl_by_erased_name(ctx, "DirectProbe").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature
        .locals()
        .iter()
        .find(|local| local.name() == "cursor")
        .unwrap()
        .shape();
    let provider = find_context_type_decl_by_erased_name(ctx, "FactoryCursor").unwrap();
    let contract = source_native_spliterator_view_contract(provider, ctx)
        .expect("actual selected owning SOURCE producer contract");
    assert!(
        contract.managed,
        "fixture must exercise WRITE producer, not ordinary READ ingress"
    );
    assert!(
        !matches!(target.view, ViewShape::SourceSpliteratorWrite(_)),
        "public target retains READ"
    );
    let adapted = lower_source_spliterator_implementor_adapter(
        &function_call_projection(RustExpr::raw_leaf("make_managed_cursor"), vec![]),
        "FactoryCursor",
        target,
        ctx,
    )
    .expect("managed producer must inhabit its exact ordinary READ destination");
    let emitted = emit::emit_expr(&adapted);
    assert!(emitted.contains(".project_action("), "{emitted}");
    assert!(emitted.contains(".as_public_read_view("), "{emitted}");
    assert_eq!(
        emitted.matches("make_managed_cursor()").count(),
        1,
        "effectful managed source must be evaluated once: {emitted}"
    );
}

#[test]
fn synchronized_source_factory_requires_its_actual_owning_callback_channel() {
    // Retain the global fixture which exposed this distinct channel gap.
    // The positive local fixture exercises the existing managed WRITE bridge.
    let source = include_str!(
        "../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorReadProbe.java"
    );
    let rust = publication_test_lower_owner(
        vec![("NativeSourceSpliteratorReadProbe.java", source)],
        "NativeSourceSpliteratorReadProbe",
        "factory",
        "NativeSourceSpliteratorReadProbe",
    );
    let owner = rust
        .split_once("impl NativeSourceSpliteratorReadProbe {")
        .expect("actual source owner's implementation")
        .1;
    let factory = owner
        .split_once("pub fn factory")
        .expect("actual original factory declaration")
        .1
        .split("\n    pub fn ")
        .next()
        .unwrap();
    assert!(factory.contains("selected native SOURCE stream factory has no proved owning callback channel for its synchronized provider"),
        "a missing channel must be diagnosed at the selected source factory: {factory}");
    assert!(
        !factory.contains("JavaStream::from_spliterator_result"),
        "SOURCE Arc cannot masquerade as the legacy iterator adapter: {factory}"
    );
}
/// Observe the completed getter value and its real nullable native destination.
#[test]
fn nullable_source_cursor_getter_maps_the_completed_value_to_public_read() {
    let source = include_str!(
        "../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java"
    );
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "NativeSourceSpliteratorLocalReadProbe.java",
        source,
    )]);
    let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(
        batch,
        "NativeSourceSpliteratorLocalReadProbe",
        "run",
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "NativeSourceSpliteratorLocalReadProbe")
        .unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature
        .locals()
        .iter()
        .find(|local| local.name() == "once")
        .unwrap()
        .shape();
    let value = method
        .body
        .as_ref()
        .unwrap()
        .statements
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::VarDecl {
                name,
                initializer: Some(value),
                ..
            } if name == "once" => Some(value),
            _ => None,
        })
        .expect("original getter initializer");
    let converted = lower_expr_for_slot(value, &env, Slot::Assignment(target.clone()), ctx);
    let text = emit::emit_expr(&converted);
    assert_eq!(converted.recorded_slot_shape(), Some(target), "{text}");
    assert!(
        text.contains("from_provider") && text.contains(".map("),
        "nullable SOURCE getter must preserve null while adapting its present owning header: {text}"
    );
    assert_eq!(
        text.matches(".source_once(").count(),
        1,
        "getter effects must complete exactly once: {text}"
    );
}

#[test]
fn native_spliterator_erasure_classification_preserves_selected_headers() {
    let ctx = tests::lower_test_ctx();
    for ty in [
        "java.util.Spliterator<java.lang.Object>",
        "java.util.Spliterator.OfInt",
        "java.util.Spliterator.OfLong",
        "java.util.Spliterator.OfDouble",
    ] {
        for sync in [false, true] {
            for nullable in [false, true] {
                for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow] {
                    let mut shape =
                        RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(ty));
                    shape.native_allocation =
                        crate::storage_strategy::StoragePlacement::new(true, false, sync);
                    shape.ownership = ownership;
                    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
                    if nullable {
                        shape.java_ty = crate::types::nullable_java_type(shape.java_ty);
                    }
                    assert!(
                        slot_retains_native_spliterator_header(&shape, ctx),
                        "{shape:?}"
                    );
                    assert!(
                        !slot_targets_erased_object_type_with_ctx(
                            &Slot::Assignment(shape.clone()),
                            ctx
                        ),
                        "{shape:?}"
                    );
                    let mut erased = shape.clone();
                    erased.view = ViewShape::ErasedObjectView;
                    assert!(!slot_retains_native_spliterator_header(&erased, ctx));
                    assert!(slot_targets_erased_object_type_with_ctx(
                        &Slot::Assignment(erased),
                        ctx
                    ));
                }
            }
        }
    }
    let mut shape = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(
        "java.util.Spliterator.OfInt",
    ));
    assert!(
        !slot_retains_native_spliterator_header(&shape, ctx),
        "nominal type is not a selected header"
    );
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, false);
    let mut foreign = shape.clone();
    foreign.java_ty = crate::parser::parse_hierarchy_type("other.Spliterator.OfInt");
    assert!(!slot_retains_native_spliterator_header(&foreign, ctx));
    let parsed = crate::parser::parse_java_source("class Scope { static <java> void f() {} }");
    let method = parsed.program.types[0]
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .unwrap();
    let binder = LowerCtx {
        current_method_decl: Some(method),
        ..ctx
    };
    assert!(!slot_retains_native_spliterator_header(&shape, binder));
    let parsed = crate::parser::parse_java_source("interface Spliterator { interface OfInt {} }");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let mut facts = ctx.facts.clone();
    facts.extend_from(resolved.facts);
    let source_ctx = tests::lower_test_ctx_with_facts(facts);
    let mut source = shape.clone();
    source.java_ty = crate::parser::parse_hierarchy_type("Spliterator.OfInt");
    assert!(!slot_retains_native_spliterator_header(&source, source_ctx));
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.util.Spliterator.OfInt".into(),
            rust_type_name: "JavaLocalSpliterator".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(!slot_retains_native_spliterator_header(
        &shape,
        tests::lower_test_ctx_with_facts(facts)
    ));
}

#[test]
fn native_spliterator_field_reads_retain_the_current_complete_header() {
    let source = include_str!(
        "../tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java"
    );
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "NativeSourceSpliteratorLocalReadProbe.java", source,
    )]);
    let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(
        batch, "NativeSourceSpliteratorLocalReadProbe", "run",
    );
    let owner = find_context_type_decl_by_erased_name(ctx, "NativeSourceSpliteratorLocalReadProbe").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let holder = signature.locals().iter().find(|local| local.name() == "h").unwrap();
    env.insert_local_shape("h", holder.shape().clone());
    let field = crate::parser::parse_expr("h.stored");
    let actual = physical_call_value_shape(&field, &env, ctx);
    assert!(native_spliterator::retained_header(&actual, &env, ctx).is_some(), "{actual:?}");
    let copy = |target: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx| {
        lower_shared_native_field_handle_for_slot(
            &field, env, &Slot::Argument(target.clone()), ctx, &ExprRefinements::default(),
        )
    };
    let retained = copy(&actual, &env, ctx).expect("original nullable field has the selected owning header");
    let text = emit::emit_expr(&retained);
    assert!(text.contains("Clone::clone(&h.stored)"), "{text}");
    assert!(!text.contains("clone_box") && !text.contains("ok_or"), "copy header/null without copying Item or checking receiver presence: {text}");
    for change in 0..6 {
        let mut target = actual.clone();
        match change {
            0 => target.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true),
            1 => target.view = ViewShape::ErasedObjectView,
            2 => target.erased_reference_storage.require_canonical_at(&[]),
            3 => target.nested_native_allocations.push((vec![0], crate::storage_strategy::StoragePlacement::new(true, false, false))),
            4 => target.java_ty = crate::types::without_nullable(&target.java_ty).clone(),
            _ => target.ownership = OwnershipShape::SharedBorrow,
        }
        assert!(copy(&target, &env, ctx).is_none(), "changed full field/consumer contract must not gain a header copy: {target:?}");
    }
    let mut binder = env.clone();
    let JavaType::Named { name, .. } = crate::types::without_nullable(&actual.java_ty) else { panic!("selected native owner") };
    binder.insert_type_param_declaration(name.split('.').next().unwrap(), None);
    assert!(copy(&actual, &binder, ctx).is_none());
    let mut facts = ctx.facts.clone();
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.util.Spliterator".into(), rust_type_name: "JavaLocalSpliterator".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    assert!(copy(&actual, &env, LowerCtx { facts: &facts, ..ctx }).is_none());
    let body = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
    assert!(!body.contains("__java_spliterator_receiver = h.stored;"), "{body}");
    assert!(body.matches("Clone::clone(&h.stored)").count() >= 2, "repeated field receivers must retain the holder: {body}");
    assert_eq!(body.matches(".source_once(").count(), 1, "later whole-holder use remains valid: {body}");
}
