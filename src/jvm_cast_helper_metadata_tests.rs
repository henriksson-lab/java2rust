use super::*;
use std::collections::BTreeMap;
fn u2(out: &mut Vec<u8>, n: u16) {
    out.extend(n.to_be_bytes());
}
fn u4(out: &mut Vec<u8>, n: u32) {
    out.extend(n.to_be_bytes());
}
fn utf8(out: &mut Vec<u8>, s: &str) {
    out.push(1);
    u2(out, s.len() as u16);
    out.extend(s.as_bytes());
}
fn code(out: &mut Vec<u8>, bytes: &[u8]) {
    u2(out, 1);
    u2(out, 9);
    u4(out, 12 + bytes.len() as u32);
    u2(out, 1);
    u2(out, 1);
    u4(out, bytes.len() as u32);
    out.extend(bytes);
    u2(out, 0);
    u2(out, 0);
}
fn fixture(target: &str) -> Vec<u8> {
    fixture_profile(target, false)
}
fn fixture_profile(target: &str, nesting: bool) -> Vec<u8> {
    fixture_operation(
        target,
        nesting,
        crate::jvm_cast_helpers::HelperOperation::CheckCast,
    )
}
fn fixture_operation(
    target: &str,
    nesting: bool,
    operation: crate::jvm_cast_helpers::HelperOperation,
) -> Vec<u8> {
    let mut out = vec![];
    u4(&mut out, 0xcafebabe);
    u2(&mut out, 0);
    u2(&mut out, 63);
    u2(&mut out, if nesting { 15 } else { 14 });
    utf8(&mut out, "fixture/Cast");
    out.push(7);
    u2(&mut out, 1);
    utf8(&mut out, "java/lang/Object");
    out.push(7);
    u2(&mut out, 3);
    utf8(&mut out, "<init>");
    utf8(&mut out, "()V");
    out.push(12);
    u2(&mut out, 5);
    u2(&mut out, 6);
    out.push(10);
    u2(&mut out, 4);
    u2(&mut out, 7);
    utf8(&mut out, "Code");
    utf8(&mut out, "cast_0000");
    utf8(&mut out, operation.descriptor());
    utf8(&mut out, target);
    out.push(7);
    u2(&mut out, 12);
    if nesting {
        utf8(&mut out, "InnerClasses");
    }
    u2(&mut out, 0x31);
    u2(&mut out, 2);
    u2(&mut out, 4);
    u2(&mut out, 0);
    u2(&mut out, 0);
    u2(&mut out, 2);
    u2(&mut out, 2);
    u2(&mut out, 5);
    u2(&mut out, 6);
    code(&mut out, &[0x2a, 0xb7, 0, 8, 0xb1]);
    u2(&mut out, 9);
    u2(&mut out, 10);
    u2(&mut out, 11);
    code(
        &mut out,
        &[0x2a, operation.opcode(), 0, 13, operation.return_opcode()],
    );
    if nesting {
        u2(&mut out, 1);
        u2(&mut out, 14);
        u4(&mut out, 2);
        u2(&mut out, 0);
    } else {
        u2(&mut out, 0);
    }
    out
}
fn expected(target: &str) -> BTreeMap<String, String> {
    [("cast_0000".into(), target.into())].into_iter().collect()
}
#[test]
fn exact_literal_cast_helper_accepts_class_and_source_array_operands() {
    for (cp, target) in [
        ("java/lang/String", "Ljava/lang/String;"),
        ("[Lpkg/Owner;", "[Lpkg/Owner;"),
        ("[[Ljava/lang/String;", "[[Ljava/lang/String;"),
    ] {
        let header = parse(&fixture(cp)).unwrap();
        header
            .validate_cast_helper("fixture.Cast", &expected(target))
            .unwrap();
        assert!(
            header
                .validate_cast_helper("foreign.Cast", &expected(target))
                .is_err()
        );
    }
}
#[test]
fn literal_cast_rejects_wrong_pool_kind_target_and_malformed_array() {
    let header = parse(&fixture("java/lang/String")).unwrap();
    assert!(
        header
            .validate_cast_helper("fixture.Cast", &expected("Ljava/lang/Object;"))
            .is_err()
    );
    for index in [0, 10, 12] {
        let mut wrong = header.clone();
        wrong.methods[1].code.as_mut().unwrap().bytes[3] = index;
        assert!(
            wrong
                .validate_cast_helper("fixture.Cast", &expected("Ljava/lang/String;"))
                .is_err()
        );
    }
    let bad = parse(&fixture("[V")).unwrap();
    assert!(
        bad.validate_cast_helper("fixture.Cast", &expected("[V"))
            .is_err()
    );
    let mut wrong = header;
    let Pool::Member { owner, .. } = &mut wrong.pool[8] else {
        panic!("member")
    };
    *owner = 2;
    assert!(
        wrong
            .validate_cast_helper("fixture.Cast", &expected("Ljava/lang/String;"))
            .is_err()
    );
}
#[test]
fn helper_whole_class_profile_declines_effects_extra_flow_and_signature_changes() {
    let header = parse(&fixture("java/lang/String")).unwrap();
    let targets = expected("Ljava/lang/String;");
    let nested = parse(&fixture_profile("java/lang/String", true)).unwrap();
    assert!(
        nested
            .validate_cast_helper("fixture.Cast", &targets)
            .is_err()
    );
    let mutations: Vec<Box<dyn Fn(&mut ClassHeader)>> = vec![
        Box::new(|h| h.structural_nesting = true),
        Box::new(|h| h.flags |= 0x400),
        Box::new(|h| h.superclass = Some("source.Parent".into())),
        Box::new(|h| h.interfaces.push("source.Listener".into())),
        Box::new(|h| {
            h.fields.push(FieldHeader {
                name: "value".into(),
                descriptor: "I".into(),
                flags: 8,
                constant: None,
            })
        }),
        Box::new(|h| h.methods[1].flags |= 0x20),
        Box::new(|h| h.methods[1].descriptor = "(Ljava/lang/Object;)Ljava/lang/String;".into()),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes.push(0)),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes[1] = 0xc1),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().max_stack = 2),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().max_locals = 2),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().exception_handlers = 1),
        Box::new(|h| h.methods[0].code.as_mut().unwrap().bytes[1] = 0xb8),
        Box::new(|h| {
            let mut method = h.methods[0].clone();
            method.name = "<clinit>".into();
            method.flags = 8;
            h.methods.push(method);
        }),
    ];
    for (i, mutate) in mutations.iter().enumerate() {
        let mut h = header.clone();
        mutate(&mut h);
        assert!(
            h.validate_cast_helper("fixture.Cast", &targets).is_err(),
            "mutation{i}"
        );
    }
    assert!(
        header
            .validate_cast_helper("fixture.Cast", &BTreeMap::new())
            .is_err()
    );
    let mut more = targets;
    more.insert("cast_0001".into(), "Ljava/lang/Object;".into());
    assert!(header.validate_cast_helper("fixture.Cast", &more).is_err());
}

#[test]
fn exact_instanceof_profile_and_mixed_class_require_typed_boolean_abi() {
    use crate::jvm_cast_helpers::HelperOperation as Op;
    let mut header = parse(&fixture_operation("pkg/Target", false, Op::InstanceOf)).unwrap();
    let mut methods =
        BTreeMap::from([("cast_0000".into(), (Op::InstanceOf, "Lpkg/Target;".into()))]);
    header
        .validate_type_helper("fixture.Cast", &methods)
        .unwrap();
    assert!(
        header
            .validate_cast_helper("fixture.Cast", &expected("Lpkg/Target;"))
            .is_err()
    );
    let mut cast = header.methods[1].clone();
    cast.name = "checked".into();
    cast.descriptor = Op::CheckCast.descriptor().into();
    cast.code.as_mut().unwrap().bytes[1] = Op::CheckCast.opcode();
    cast.code.as_mut().unwrap().bytes[4] = Op::CheckCast.return_opcode();
    header.methods.push(cast);
    methods.insert("checked".into(), (Op::CheckCast, "Lpkg/Target;".into()));
    header
        .validate_type_helper("fixture.Cast", &methods)
        .unwrap();
    let mut duplicate = header.clone();
    duplicate.methods[2] = duplicate.methods[1].clone();
    assert!(
        duplicate
            .validate_type_helper("fixture.Cast", &methods)
            .is_err()
    );
}
#[test]
fn instanceof_profile_rejects_opcode_return_pool_and_effect_mismatches() {
    use crate::jvm_cast_helpers::HelperOperation as Op;
    let header = parse(&fixture_operation("pkg/Target", false, Op::InstanceOf)).unwrap();
    let methods = BTreeMap::from([("cast_0000".into(), (Op::InstanceOf, "Lpkg/Target;".into()))]);
    let mutations: Vec<Box<dyn Fn(&mut ClassHeader)>> = vec![
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes[1] = 0xc0),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes[4] = 0xb0),
        Box::new(|h| h.methods[1].descriptor = Op::CheckCast.descriptor().into()),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes[3] = 12),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().exception_handlers = 1),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().max_stack = 2),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes.push(0)),
        Box::new(|h| h.structural_nesting = true),
        Box::new(|h| h.methods[1].flags |= 0x20),
    ];
    for (index, mutate) in mutations.iter().enumerate() {
        let mut wrong = header.clone();
        mutate(&mut wrong);
        assert!(
            wrong
                .validate_type_helper("fixture.Cast", &methods)
                .is_err(),
            "mutation {index}"
        );
    }
    let foreign = BTreeMap::from([("cast_0000".into(), (Op::InstanceOf, "Lpkg/Other;".into()))]);
    assert!(
        header
            .validate_type_helper("fixture.Cast", &foreign)
            .is_err()
    );
}

#[test]
fn javac_object_cast_identity_is_exact_and_cannot_authorize_other_targets_or_predicates() {
    use crate::jvm_cast_helpers::HelperOperation as Op;
    let mut identity = parse(&fixture("java/lang/Object")).unwrap();
    identity.methods[1].code.as_mut().unwrap().bytes = vec![0x2a, 0xb0];
    identity
        .validate_cast_helper("fixture.Cast", &expected("Ljava/lang/Object;"))
        .unwrap();
    for target in ["Ljava/lang/String;", "[Ljava/lang/Object;", "LObject;"] {
        assert!(
            identity
                .validate_cast_helper("fixture.Cast", &expected(target))
                .is_err(),
            "target {target}"
        );
    }
    let predicate = BTreeMap::from([(
        "cast_0000".into(),
        (Op::InstanceOf, "Ljava/lang/Object;".into()),
    )]);
    let mut bool_abi = identity.clone();
    bool_abi.methods[1].descriptor = Op::InstanceOf.descriptor().into();
    assert!(
        bool_abi
            .validate_type_helper("fixture.Cast", &predicate)
            .is_err()
    );
    let mutations: Vec<Box<dyn Fn(&mut ClassHeader)>> = vec![
        Box::new(|h| h.methods[1].flags = 0x0001),
        Box::new(|h| h.methods[1].descriptor = "(Ljava/lang/String;)Ljava/lang/Object;".into()),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().exception_handlers = 1),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().max_stack = 2),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().max_locals = 2),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes = vec![0x01, 0xb0]),
        Box::new(|h| h.methods[1].code.as_mut().unwrap().bytes.push(0)),
    ];
    for (index, mutate) in mutations.into_iter().enumerate() {
        let mut wrong = identity.clone();
        mutate(&mut wrong);
        assert!(
            wrong
                .validate_cast_helper("fixture.Cast", &expected("Ljava/lang/Object;"))
                .is_err(),
            "mutation {index}"
        );
    }
}
