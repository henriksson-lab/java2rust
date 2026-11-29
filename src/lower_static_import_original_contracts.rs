//! Original-attributed static imported array owner/storage diagnostics.
//! Tiny packet selection is separate from full-corpus delivery evidence.
use super::*;

const UTIL: &str = r#"package org.apache.commons.cli;
public final class Util { public static final String[] EMPTY_STRING_ARRAY = {}; }
"#;
const OPTION: &str = r#"package org.apache.commons.cli;
import static org.apache.commons.cli.Util.EMPTY_STRING_ARRAY;
import java.util.ArrayList;
import java.util.List;
public class Option {
 private final List<String> values = new ArrayList<>();
 public boolean hasNoValues() { return values.isEmpty(); }
 public String[] getValues() { return hasNoValues() ? null : values.toArray(EMPTY_STRING_ARRAY); }
}
"#;

#[test]
fn original_static_array_import_reports_current_owner_and_storage_first_gate() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![
        ("org/apache/commons/cli/Util.java", UTIL),
        ("org/apache/commons/cli/Option.java", OPTION),
    ]);
    let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(
        batch,
        "org.apache.commons.cli.Option",
        "get_values",
    );
    assert_eq!(
        ctx.program.types.len(),
        1,
        "actual Option primary unit only"
    );
    assert!(!ctx.program.types.iter().any(|ty| ty.name.ends_with("Util")));
    assert!(
        ctx.support_local_type_program
            .types
            .iter()
            .any(|ty| ty.name.ends_with("Util")),
        "Util remains co-emitted support, not primary"
    );
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| Some(ty.name.as_str()) == ctx.current_type)
        .unwrap();
    let statement = &method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(Expr::Ternary {
        else_expr: to_array,
        ..
    })) = statement
    else {
        panic!("actual original getValues ternary return");
    };
    let plan = existing_collection_array_plan(to_array, &env, ctx).unwrap_or_else(|| {
        panic!(
            "DIAGNOSTIC_INVALID existing_collection_array_plan missing; actual toArray={to_array:?}"
        )
    });
    let Expr::Call { args, .. } = to_array.as_ref() else {
        panic!("actual toArray call");
    };
    assert!(
        std::ptr::eq(plan.array, &args[0]),
        "destination receipt must retain original AST reference"
    );
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC actual_owner={} method={} span={:?} source_origin={:?} destination={:?} physical={:?}",
        owner.name,
        method.name,
        method.span,
        owner.original_declaration,
        plan.array,
        physical_call_value_shape(plan.array, &env, ctx)
    );
    let Expr::FieldAccess(receiver, field, origin) = plan.array else {
        panic!(
            "DIAGNOSTIC_FIRST destination did not retain resolver's imported FieldAccess: {:?}",
            plan.array
        );
    };
    let receiver_kind = match receiver.as_ref() {
        Expr::Var(_, _) => "opaque-owner-Var",
        Expr::FieldAccess(_, _, _) => "receiver-FieldAccess-tree",
        _ => "other-receiver",
    };
    let lexical = selected_lexical_type_owner(receiver, &env, ctx);
    let selected_field = env
        .type_env()
        .scoped_type_prefix_bindings()
        .and_then(|scope| scope.source_static_field(receiver, field, env.type_env()));
    let storage_owner = static_storage_owner_type_name(receiver, &env, ctx);
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC receiver_kind={receiver_kind} receiver={receiver:?} field={field} origin={origin:?} lexical_owner={lexical:?} selected_source_field={selected_field:?} storage_owner={storage_owner:?}"
    );
    let Some(storage_owner) = storage_owner else {
        panic!(
            "DIAGNOSTIC_FIRST static_storage_owner_type_name declined (opaque Var and tree use distinct branches)"
        );
    };
    let preferred = preferred_static_storage_context_type(&storage_owner, ctx);
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC canonical_source_owner={} preferred={:?}",
        ctx.source_symbols.source_type_name(&storage_owner),
        preferred.map(|ty| (&ty.name, &ty.original_declaration))
    );
    let Some((declaring, decl)) = find_static_storage_owner_field(&storage_owner, field, ctx)
    else {
        panic!("DIAGNOSTIC_FIRST exact static field declaration lookup declined");
    };
    let associated = crate::item_assembly::static_final_field_has_associated_const(declaring, decl);
    let actual = ctx
        .signatures
        .required_declared_field_shape(declaring, decl);
    let access_name = static_storage_access_name_for_owner(&storage_owner, field, &env, ctx);
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC declaring={} owner_origin={:?} declaration_name={} declaration_span={:?} modifiers={:?} associated_constant={associated} actual={actual:?} access_name={access_name:?}",
        declaring.name, declaring.original_declaration, decl.name, decl.span, decl.modifiers
    );
    assert!(
        !associated,
        "array storage must not become a scalar associated constant"
    );
    let direct = lower_declared_static_storage_field_access(&storage_owner, field, ctx);
    let slotted = lower_static_storage_field_access_for_slot(
        receiver,
        field,
        &env,
        &Slot::Argument(plan.destination.clone()),
        ctx,
    );
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC direct_accessor={:?} slotted_accessor={:?}",
        direct.as_ref().map(emit::emit_expr),
        slotted.as_ref().map(emit::emit_expr)
    );
    assert!(
        direct.is_some(),
        "DIAGNOSTIC_FIRST authoritative declared accessor declined"
    );
    assert!(
        slotted.is_some(),
        "DIAGNOSTIC_FIRST slotted accessor name/shape/admission declined"
    );
    assert!(!emit::emit_expr(direct.as_ref().unwrap()).contains("compile_error!"),
        "declared accessor must be an admitted value");
    assert!(!emit::emit_expr(slotted.as_ref().unwrap()).contains("compile_error!"),
        "a refusal is not a successful slotted producer");
    eprintln!(
        "STATIC_IMPORT_DIAGNOSTIC NONREPRODUCTION all owner/declaration/slot/accessor gates passed in this exact two-unit packet; current primary is separate from Util support; default provider facts/full29 failure remain separate"
    );
}

#[test]
fn mixed_package_original_static_array_uses_selected_source_field_producer() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![
        ("observer/Boundary.java", r#"package observer;
import org.apache.commons.cli.Option;
public final class Boundary { public static String[] observe(Option value) { return value.getValues(); } }
"#),
        ("org/apache/commons/cli/Util.java", r#"package org.apache.commons.cli;
final class Util { static final String[] EMPTY_STRING_ARRAY = {}; }
"#),
        ("org/apache/commons/cli/Option.java", r#"package org.apache.commons.cli;
import static org.apache.commons.cli.Util.EMPTY_STRING_ARRAY;
import java.util.ArrayList;
import java.util.List;
public class Option {
 private final List<String> values = new ArrayList<>();
 public boolean hasNoValues() { return values.isEmpty(); }
 public String[] getValues() { return hasNoValues() ? null : values.toArray(EMPTY_STRING_ARRAY); }
}
"#),
    ]);
    let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(
        batch, "org.apache.commons.cli.Option", "get_values",
    );
    assert_eq!(ctx.program.package.as_deref(), Some("org.apache.commons.cli"));
    assert_eq!(ctx.support_local_type_program.package.as_deref(), Some("observer"),
        "merge keeps first nonempty package; observer unit is deliberately first");
    assert_ne!(ctx.support_local_type_program.package, ctx.program.package,
        "reducer must genuinely erase Util's own Program package context");
    let Stmt::Return(Some(Expr::Ternary { else_expr, .. })) =
        &method.body.as_ref().unwrap().statements[0]
    else { panic!("actual original ternary return"); };
    let plan = existing_collection_array_plan(else_expr, &env, ctx)
        .expect("real existing-array destination plan");
    let Expr::Call { args, .. } = else_expr.as_ref() else { panic!("actual toArray call"); };
    assert!(std::ptr::eq(plan.array, &args[0]));
    let Expr::FieldAccess(receiver, field, _) = plan.array
    else { panic!("imported field must retain original expanded expression"); };
    let selected = env.type_env().scoped_type_prefix_bindings().unwrap()
        .source_static_field(receiver, field, env.type_env()).unwrap();
    assert!(selected.storage_key_unique);
    assert_eq!(selected.java_name, "EMPTY_STRING_ARRAY");
    assert!(ctx.signatures.exact_source_field_shape(
        &selected.declaring_owner, &selected.java_name,
    ).is_some());
    eprintln!("MIXED_STATIC owner={:?} supportpackage={:?} legacy_owner={:?} selected={:?}",
        ctx.current_type, ctx.support_local_type_program.package,
        static_storage_owner_type_name(receiver, &env, ctx), selected);
    let value = lower_static_storage_field_access_for_slot(
        receiver, field, &env, &Slot::Argument(plan.destination.clone()), ctx,
    ).expect("positive selected SOURCE receipt reaches actual static producer");
    let rendered = emit::emit_expr(&value);
    assert!(rendered.contains("__static_"), "{rendered}");
    assert!(!rendered.contains("compile_error!"), "{rendered}");
    assert!(!rendered.contains("org.apache.commons.cli.util."), "{rendered}");
    let owner = ctx.program.types.iter().find(|ty| Some(ty.name.as_str()) == ctx.current_type)
        .expect("current original source owner");
    let function = lower_method(ctx.program, owner, method, ctx);
    let method_rust = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
    assert!(method_rust.contains("__static_"), "{method_rust}");
    assert!(!method_rust.contains("compile_error!"), "{method_rust}");
    assert!(!method_rust.contains("org.apache.commons.cli.util."), "{method_rust}");
}

#[test]
fn selected_source_static_constants_keep_dedicated_producers_and_arrays_require_emission() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![
        ("observer/P.java", r#"package observer;
import library.Constants;
import library.Mode;
public class P {
 public static int constant() { return Constants.ANSWER; }
 public static Mode mode() { return Mode.READY; }
 public static String[] array() { return Constants.EMPTY; }
}
"#),
        ("library/Constants.java", r#"package library;
public class Constants {
 public static final int ANSWER = 7;
 public static final String[] EMPTY = {};
}
"#),
        ("library/Mode.java", "package library; public enum Mode { READY }"),
    ]);
    let empty = std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default());
    for name in ["constant", "mode", "array"] {
        let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(
            batch, "observer.P", name,
        );
        let Stmt::Return(Some(Expr::FieldAccess(receiver, field, _))) =
            &method.body.as_ref().unwrap().statements[0]
        else { panic!("actual original qualified field read"); };
        let unprovided = LowerCtx { source_emission: &empty, ..ctx };
        if name == "array" {
            let selected = env.type_env().scoped_type_prefix_bindings().unwrap()
                .source_static_field(receiver, field, env.type_env()).unwrap();
            assert!(selected.storage_key_unique);
            let accepted = lower_selected_source_static_storage_field_access(receiver, field, &env, None, ctx)
                .expect("actual emitted static array producer");
            assert!(!emit::emit_expr(&accepted).contains("compile_error!"));
            let refused = lower_selected_source_static_storage_field_access(receiver, field, &env, None, unprovided)
                .expect("missing storage publication is explicit, not value fallback");
            assert!(emit::emit_expr(&refused).contains("compile_error!"));
            let no_slots = SignaturePlan::default();
            let without_slot = LowerCtx { signatures: &no_slots, ..ctx };
            let refused = lower_selected_source_static_storage_field_access(receiver, field, &env, None, without_slot)
                .expect("selected declaration cannot fabricate missing solved storage");
            assert!(emit::emit_expr(&refused).contains("compile_error!"));
        } else {
            for current in [ctx, unprovided] {
                assert!(lower_selected_source_static_storage_field_access(receiver, field, &env, None, current).is_none(),
                    "dedicated constant/enum producer keeps its own authority: {name}");
            }
        }
    }
}
