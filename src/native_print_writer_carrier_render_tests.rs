//! Only the current finite builtin PrintWriter provider selects native PrintWriter storage.
use super::*;
use crate::java_ir::JavaType;
use crate::slot_shape::{BorrowTarget, OwnershipShape, RustSlotShape};

fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
fn ty(name: &str) -> JavaType { crate::parser::parse_type(name) }
fn render(shape: &RustSlotShape, facts: &FactSet) -> String {
    crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(shape, facts))
}

#[test]
fn selected_native_print_writer_keeps_intrinsic_owned_optional_and_loan_carriers() {
    let facts = facts();
    let effective = EffectiveFacts::new(&facts);
    for name in ["PrintWriter", "java.io.PrintWriter"] {
        let java = ty(name);
        assert!(effective.native_print_writer_reference_carrier(&java));
        assert!(effective.native_shared_reference_carrier(&java));
        assert!(!effective.is_copy_type(&java), "an owning Arc is not a copied Java payload");
        for nullable in [false, true] {
            for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
                for target in [BorrowTarget::Payload, BorrowTarget::Carrier] {
                    let mut shape = RustSlotShape::for_storage(if nullable {
                        crate::types::nullable_java_type(java.clone())
                    } else { java.clone() });
                    shape.ownership = ownership;
                    shape.borrow_target = target;
                    let expected = match (nullable, ownership, target) {
                        (false, OwnershipShape::Owned, _) => "JavaIoPrintWriter",
                        (false, OwnershipShape::SharedBorrow, _) => "&JavaIoPrintWriter",
                        (false, OwnershipShape::MutableBorrow, _) => "&mut JavaIoPrintWriter",
                        (true, OwnershipShape::Owned, _) => "Option<JavaIoPrintWriter>",
                        (true, OwnershipShape::SharedBorrow, _) => "Option<&JavaIoPrintWriter>",
                        (true, OwnershipShape::MutableBorrow, _) => "Option<&mut JavaIoPrintWriter>",
                        _ => unreachable!(),
                    };
                    assert_eq!(render(&shape, &facts), expected, "{shape:?}");
                }
            }
        }
        for sync in [false, true] {
            let mut shape = RustSlotShape::for_storage(java.clone());
            shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, sync);
            assert_eq!(render(&shape, &facts), "JavaIoPrintWriter", "the selected owning wrapper already retains native state: {shape:?}");
        }
    }
}

#[test]
fn selected_print_writer_generic_and_array_children_keep_the_same_physical_owner() {
    let mut facts = facts();
    for name in ["PrintWriter", "java.io.PrintWriter"] {
        facts.storage_strategies.insert(name.into(),
            crate::storage_strategy::TypeStorageFacts::default()
                .with_locally_aliased(true).with_mutated(true).with_threaded(true));
    }
    let effective = EffectiveFacts::new(&facts);
    let representations = crate::representation::RepresentationPlan::default();
    for name in ["PrintWriter", "java.io.PrintWriter"] {
        for java in [ty(name), crate::types::nullable_java_type(ty(name))] {
            let expected = if crate::types::optional_element_type(&java).is_some() { "Option<JavaIoPrintWriter>" } else { "JavaIoPrintWriter" };
            assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_java_generic_arg_with_effective_facts(&java, &effective)), expected);
            assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_java_generic_arg_with_representations(&java, &effective, &representations)), expected);
        }
        let list = JavaType::Named { name: "java.util.ArrayList".into(),
            args: vec![crate::types::nullable_java_type(ty(name))] };
        assert_eq!(render(&RustSlotShape::for_storage(list), &facts), "Vec<Option<JavaIoPrintWriter>>");
        let array = JavaType::Array(Box::new(ty(name)));
        assert_eq!(render(&RustSlotShape::for_storage(array), &facts), "Vec<Option<JavaIoPrintWriter>>");
    }
}

#[test]
fn absent_source_foreign_and_replaced_print_writer_authority_never_selects_native_carrier() {
    assert!(!EffectiveFacts::new(&FactSet::default()).native_print_writer_reference_carrier(&ty("PrintWriter")));
    let baseline = facts();
    for name in ["q.PrintWriter", "q.NativePrintWriter", "q.AlternativePrintWriter", "PrintWriter<String>", "PrintWriters", "URI"] {
        assert!(!EffectiveFacts::new(&baseline).native_print_writer_reference_carrier(&ty(name)), "nominal spelling is not a builtin PrintWriter original owner: {name}");
    }
    let mut missing = baseline.clone();
    missing.facade_abi_facts.retain(|row| !(matches!(row.key.owner_type(), "PrintWriter" | "java.io.PrintWriter") && row.key.member_name() == "flush"));
    assert!(!EffectiveFacts::new(&missing).native_print_writer_reference_carrier(&ty("PrintWriter")), "no selected operation ABI means no native physical receipt");
    for name in ["PrintWriter", "java.io.PrintWriter"] {
        let mut mapped = baseline.clone();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: name.into(), rust_type_name: "PrintWriter".into(), reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(!EffectiveFacts::new(&mapped).native_print_writer_reference_carrier(&ty(name)), "same Rust name is not positive native authority");
    }
    let parsed = crate::parser::parse_java_source("class PrintWriter {}");
    let mut source = baseline.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!EffectiveFacts::new(&source).native_print_writer_reference_carrier(&ty("PrintWriter")));
    for name in ["PrintWriter", "java"] {
        let mut env = crate::types::TypeEnv::default();
        env.insert_type_param_declaration(name, None);
        let java = if name == "java" { ty("java.io.PrintWriter") } else { ty("PrintWriter") };
        assert!(crate::external_original_reference_provider::selected(&java, &env, &baseline).is_none(), "the lexical provider receipt must be replayed before facts-only rendering");
    }
}

#[test]
fn prepared_print_writer_binder_keeps_distinct_identity_before_facts_only_rendering() {
    use crate::java_ir::Member;
    let source = "class P<PrintWriter> { PrintWriter value; java.io.PrintWriter native_value; }";
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let _receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)]).expect("actual original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let catalog = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(catalog.normalize(&mut parsed.program).is_empty());
    let owner = &parsed.program.types[0];
    let field = |name: &str| owner.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == name => Some(field), _ => None,
    }).unwrap();
    let facts = facts();
    let effective = EffectiveFacts::new(&facts);
    assert_ne!(field("value").ty, ty("PrintWriter"), "the binder must be alpha-renamed before native nominal facts run");
    assert!(!effective.native_print_writer_reference_carrier(&field("value").ty));
    assert_ne!(render(&RustSlotShape::for_storage(field("value").ty.clone()), &facts), "JavaIoPrintWriter");
    assert_eq!(field("native_value").ty, ty("java.io.PrintWriter"), "qualified original platform TYPE must not be renamed with the binder");
    assert!(effective.native_print_writer_reference_carrier(&field("native_value").ty));
    assert_eq!(render(&RustSlotShape::for_storage(field("native_value").ty.clone()), &facts), "JavaIoPrintWriter");
}

#[test]
fn prepared_callable_print_writer_binders_remain_distinct_from_platform_owner(){
    use crate::java_ir::Member;
    for source in [
        "class P { <PrintWriter> PrintWriter f(PrintWriter value) { return value; } }",
        "class P { <PrintWriter> P(PrintWriter value) {} }",
    ] {
        let mut parsed=crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut [(&mut parsed.program,source)]).expect("original TYPE census");
        assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        let catalog=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
        assert!(catalog.normalize(&mut parsed.program).is_empty());
        let params=parsed.program.types[0].members.iter().find_map(|member|match member {
            Member::Method(method)=>Some(&method.params),
            Member::Constructor(ctor)=>Some(&ctor.params),_=>None,
        }).expect("callable binder");
        assert_eq!(params.len(),1);
        assert_ne!(params[0].ty,ty("PrintWriter"),"{source}");
        assert!(!EffectiveFacts::new(&facts()).native_print_writer_reference_carrier(&params[0].ty));
    }
}
