use super::*;
use crate::java_ir::{Member, Modifier};

fn resolved_source(source: &str) -> crate::resolve::ResolvedProgram {
    let parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    resolved
}

#[test]
fn source_implicit_constructor_keeps_abi_despite_external_same_leaf_arities() {
    let output = resolved_source("package p; class BinaryCodec {} class Use { BinaryCodec make(){return new BinaryCodec();} }");
    let mut count = 0;
    crate::semantic_analysis::walk_program_exprs(&output.program, &mut |expr| {
        if let Expr::New { resolved: Some(selected), args, .. } = expr {
            assert_eq!(selected.rust_name, "new");
            assert!(EffectiveFacts::new(&output.facts)
                .has_parsed_source_type_capability_for_name(&selected.declaring_type));
            assert_eq!(constructor_rust_name(&selected.constructed_type, Some(selected), &output.facts, args.len()), "new");
            count += 1;
        }
    });
    assert_eq!(count, 1);
}

fn external_constructor(owner: &str) -> ResolvedConstructor {
    ResolvedConstructor {
        invocation: None, declaring_type: owner.into(), rust_name: "new".into(),
        constructed_type: crate::parser::parse_hierarchy_type(owner), params: vec![], arg_coercions: vec![],
    }
}

#[test]
fn genuine_external_constructor_arity_survives_source_leaf_collision() {
    let source = resolved_source("package p; class BinaryCodec {} class File {}");
    for (owner, arities) in [("htsjdk.samtools.util.BinaryCodec", &[0, 1][..]),
                             ("java.io.File", &[1, 2][..])] {
        let selected = external_constructor(owner);
        assert!(!EffectiveFacts::new(&source.facts).has_parsed_source_type_capability_for_name(owner));
        for &arity in arities {
            assert_eq!(constructor_rust_name(&selected.constructed_type, Some(&selected), &source.facts, arity),
                       format!("new_{arity}"), "{owner}");
        }
    }
}

#[test]
fn source_overloaded_constructor_keeps_its_selected_member_name() {
    let output = resolved_source("class BinaryCodec { BinaryCodec(){} BinaryCodec(int n){} } class Use { BinaryCodec make(){return new BinaryCodec(7);} }");
    let mut count = 0;
    crate::semantic_analysis::walk_program_exprs(&output.program, &mut |expr| {
        if let Expr::New { resolved: Some(selected), args, .. } = expr {
            assert_eq!(selected.rust_name, "new_int");
            assert_eq!(constructor_rust_name(&selected.constructed_type, Some(selected), &output.facts, args.len()), "new_int");
            count += 1;
        }
    });
    assert_eq!(count, 1);
}

const INHERITED: &str = "package p; interface Encoder {Object encode(Object x);} interface BinaryEncoder extends Encoder {byte[] encode(byte[] x);} interface Decoder {Object decode(Object x);} interface BinaryDecoder extends Decoder {byte[] decode(byte[] x);} class Use {Object e(BinaryEncoder e,Object x){return e.encode(x);} byte[] eb(BinaryEncoder e,byte[] x){return e.encode(x);} Object d(BinaryDecoder d,Object x){return d.decode(x);} byte[] db(BinaryDecoder d,byte[] x){return d.decode(x);}}";

fn assert_inherited_names(program: &crate::java_ir::Program) {
    for (owner, base) in [("BinaryEncoder", "encode"), ("BinaryDecoder", "decode")] {
        let ty = program.types.iter().find(|ty| ty.name.rsplit('.').next() == Some(owner)).unwrap();
        let inherited = ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.modifiers.contains(&Modifier::InheritedContract) => Some(method),
            _ => None,
        }).expect("materialized inherited abstract method");
        let declared = ty.members.iter().find_map(|member| match member {
            Member::Method(method) if !method.modifiers.contains(&Modifier::InheritedContract) => Some(method),
            _ => None,
        }).unwrap();
        assert_eq!(inherited.rust_name.as_deref(), Some(base));
        assert_eq!(declared.rust_name.as_deref(), Some(format!("{base}_byte_array").as_str()));
        let contract = crate::representation_lowering::specialized_interface_abstract_contracts(program, ty)
            .into_iter().find(|contract| contract.owner.name != ty.name).unwrap();
        assert_eq!(inherited.rust_name, contract.method.rust_name, "synthetic surface and actual trait declaration agree");
    }
}

#[test]
fn inherited_abstract_interface_overloads_keep_actual_parent_abi() {
    let output = resolved_source(INHERITED);
    assert_inherited_names(&output.program);
    let mut selected = Vec::new();
    crate::semantic_analysis::walk_program_exprs(&output.program, &mut |expr| {
        if let Expr::Call { name, resolved: Some(call), .. } = expr {
            if matches!(name.as_str(), "encode" | "decode") { selected.push(call.rust_name.clone()); }
        }
    });
    selected.sort();
    assert_eq!(selected, ["decode", "decode_byte_array", "encode", "encode_byte_array"]);
}

#[test]
fn inherited_contract_context_naming_is_idempotent_and_order_independent() {
    let source = "interface BinaryEncoder extends Encoder {byte[] encode(byte[] x);} interface BinaryDecoder extends Decoder {byte[] decode(byte[] x);} interface Decoder {Object decode(Object x);} interface Encoder {Object encode(Object x);}";
    let mut program = crate::parser::parse_java_source(source).program;
    crate::resolve::assign_rust_names_to_context_program(&mut program);
    assert_inherited_names(&program);
    let first = program.clone();
    crate::resolve::assign_rust_names_to_context_program(&mut program);
    assert_eq!(program, first);
}

#[test]
fn declared_interface_override_does_not_borrow_ancestor_abi() {
    let output = resolved_source("interface Parent {Object f(Object x);} interface Child extends Parent {Object f(Object x);byte[] f(byte[] x);}");
    let child = output.program.types.iter().find(|ty| ty.name == "Child").unwrap();
    let names = child.members.iter().filter_map(|member| match member {
        Member::Method(method) if method.name == "f" => Some(method.rust_name.clone().unwrap()),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(names, ["f_object", "f_byte_array"]);
    assert!(!child.members.iter().any(|member| matches!(member, Member::Method(method)
        if method.modifiers.contains(&Modifier::InheritedContract))));
}
