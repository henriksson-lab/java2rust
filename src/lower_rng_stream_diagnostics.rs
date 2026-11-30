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
