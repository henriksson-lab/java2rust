use super::*;
fn short(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_be_bytes());
}
fn int(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_be_bytes());
}
fn text(out: &mut Vec<u8>, value: &str) {
    out.push(1);
    short(out, value.len() as u16);
    out.extend(value.as_bytes());
}
fn fixture_with_descriptor(descriptor: &str) -> Vec<u8> {
    let mut out = vec![];
    int(&mut out, 0xcafebabe);
    short(&mut out, 0);
    short(&mut out, 63);
    short(&mut out, 11);
    text(&mut out, "fixture/Owner");
    out.push(7);
    short(&mut out, 1);
    text(&mut out, "java/lang/Object");
    out.push(7);
    short(&mut out, 3);
    text(&mut out, "forRemoval");
    text(&mut out, descriptor);
    text(&mut out, "ConstantValue");
    out.push(3);
    int(&mut out, 1);
    text(&mut out, "get");
    text(&mut out, "()Z");
    short(&mut out, 0x21);
    short(&mut out, 2);
    short(&mut out, 4);
    short(&mut out, 0);
    short(&mut out, 1);
    short(&mut out, 0x18);
    short(&mut out, 5);
    short(&mut out, 6);
    short(&mut out, 1);
    short(&mut out, 7);
    int(&mut out, 2);
    short(&mut out, 8);
    short(&mut out, 1);
    short(&mut out, 0x109);
    short(&mut out, 9);
    short(&mut out, 10);
    short(&mut out, 0);
    short(&mut out, 0);
    out
}
fn fixture() -> Vec<u8> {
    fixture_with_descriptor("Z")
}
#[test]
fn complete_field_and_method_headers_keep_actual_binary_identity() {
    let bytes = fixture();
    let header = parse(&bytes).unwrap();
    assert_eq!(header.binary_name(), "fixture.Owner");
    assert_eq!(header.super_binary(), Some("java.lang.Object"));
    assert!(header.interface_binaries().is_empty());
    let field = header.field("forRemoval").unwrap();
    assert_eq!(field.descriptor(), "Z");
    assert!(field.is_static() && field.is_final());
    assert_eq!(field.constant(), Some(&ConstantValue::Integer(1)));
    assert_eq!(header.methods()[0].descriptor(), "()Z");
    assert!(header.field("for_removal").is_err());
}
#[test]
fn every_truncated_header_and_trailing_bytes_are_rejected() {
    let bytes = fixture();
    for end in 0..bytes.len() {
        assert!(parse(&bytes[..end]).is_err(), "{end}");
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(parse(&trailing).is_err());
}
#[test]
fn descriptor_parser_preserves_array_binary_names_and_rejects_invalid_voids() {
    assert_eq!(
        field_descriptor("[Lpkg/Outer$Inner;").unwrap(),
        ValueType::Reference("[Lpkg/Outer$Inner;".into())
    );
    let method = method_descriptor("(ZCI[Ljava/lang/Object;)Ljava/lang/String;").unwrap();
    assert_eq!(method.parameters().len(), 4);
    assert_eq!(
        method.result(),
        &ValueType::Reference("Ljava/lang/String;".into())
    );
    for value in ["V", "[V", "L;", "Lbad.name;", "Iextra"] {
        assert!(field_descriptor(value).is_err(), "{value}");
    }
    assert!(method_descriptor("(V)V").is_err());
    assert!(method_descriptor("()VV").is_err());
}
#[test]
fn modified_utf8_keeps_unpaired_units_and_supplementary_pairs_without_replacement() {
    assert_eq!(
        modified_utf8(&[0xc0, 0x80, 0xed, 0xa0, 0x80]).unwrap(),
        vec![0, 0xd800]
    );
    assert_eq!(
        modified_utf8(&[0xed, 0xa0, 0x81, 0xed, 0xb0, 0x80]).unwrap(),
        vec![0xd801, 0xdc00]
    );
    for bytes in [
        &[0][..],
        &[0xc1, 0x81],
        &[0xf0, 0x90, 0x80, 0x80],
        &[0xe0, 0x80, 0x81],
    ] {
        assert!(modified_utf8(bytes).is_err());
    }
}

#[test]
fn constant_pool_value_must_match_exact_declared_field_descriptor() {
    for descriptor in ["J", "F", "D", "Ljava/lang/String;", "Ljava/lang/Object;"] {
        assert!(
            parse(&fixture_with_descriptor(descriptor)).is_err(),
            "{descriptor}"
        );
    }
    for descriptor in ["Z", "B", "S", "C", "I"] {
        assert!(
            parse(&fixture_with_descriptor(descriptor)).is_ok(),
            "{descriptor}"
        );
    }
}
#[test]
fn empty_internal_name_segments_are_not_class_identity() {
    for descriptor in ["L/foo;", "Lfoo/;", "Lfoo//Bar;", "[Lfoo//Bar;"] {
        assert!(field_descriptor(descriptor).is_err(), "{descriptor}");
    }
}

const BRIDGE: &str = "java2rust.generated.SourceBridge";
const ABI: &str = "(ILjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";
fn with_callback_code(prefix: &[u8], owner: &str, descriptor: &str) -> ClassHeader {
    let mut header = parse(&fixture()).unwrap();
    let start = header.pool.len() as u16;
    header.pool.extend([
        Pool::Utf16(owner.replace('.', "/").encode_utf16().collect()),
        Pool::Class(start),
        Pool::Utf16("invoke".encode_utf16().collect()),
        Pool::Utf16(descriptor.encode_utf16().collect()),
        Pool::NameType {
            name: start + 2,
            descriptor: start + 3,
        },
        Pool::Member {
            tag: 10,
            owner: start + 1,
            name_type: start + 4,
        },
    ]);
    let index = start + 5;
    let mut code = prefix.to_vec();
    code.extend([
        0x01,
        0x03,
        0xbd,
        0x00,
        0x04,
        0xb8,
        (index >> 8) as u8,
        index as u8,
        0x57,
        0xb1,
    ]);
    header.methods[0] = MethodHeader {
        name: "call".into(),
        descriptor: "()V".into(),
        flags: 0x0009,
        code: Some(MethodCode {
            bytes: code,
            max_stack: 8,
            max_locals: 300,
            exception_handlers: 0,
        }),
    };
    header
}
#[test]
fn compiled_invokestatic_requires_exact_owner_descriptor_and_actual_stack_id() {
    let header = with_callback_code(&[0x07], BRIDGE, ABI);
    let sites = header.callback_call_sites(BRIDGE, ABI).unwrap();
    assert_eq!(sites.len(), 1);
    let site = &sites[0];
    assert_eq!(
        (
            site.callback_id(),
            site.caller_binary(),
            site.method_name(),
            site.method_descriptor(),
            site.bci()
        ),
        (4, "fixture.Owner", "call", "()V", 6)
    );
    assert!(
        with_callback_code(&[0x07], "foreign.SourceBridge", ABI)
            .callback_call_sites(BRIDGE, ABI)
            .unwrap()
            .is_empty()
    );
    assert!(
        with_callback_code(
            &[0x07],
            BRIDGE,
            "(JLjava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"
        )
        .callback_call_sites(BRIDGE, ABI)
        .unwrap()
        .is_empty()
    );
    // A nearby integer constant must not be guessed as the first call operand.
    assert!(
        with_callback_code(&[0x07, 0x57, 0x1a], BRIDGE, ABI)
            .callback_call_sites(BRIDGE, ABI)
            .unwrap_err()
            .contains("not a proved integer")
    );
    // A copied initializer yields a SET, not a single constructor guess.
    let mut copied = header.clone();
    let mut second = copied.methods[0].clone();
    second.name = "<init>".into();
    second.descriptor = "(I)V".into();
    copied.methods.push(second);
    assert_eq!(copied.callback_call_sites(BRIDGE, ABI).unwrap().len(), 2);
}
#[test]
fn callback_decoder_rejects_truncation_and_branch_ambiguity_without_operand_scanning() {
    let header = with_callback_code(&[0x07], BRIDGE, ABI);
    let bytes = header.methods[0].code.as_ref().unwrap().bytes.clone();
    for end in 1..bytes.len() {
        // Instruction prefixes which happen to end at a boundary may decode;
        // a callback wrapper with truncated operand bytes must not.
        if matches!(end, 4 | 5 | 7 | 8) {
            assert!(instructions(&bytes[..end]).is_err(), "{end}");
        }
    }
    assert_eq!(
        instructions(&[0x11, 0xb8, 0x00, 0x57, 0xb1]).unwrap().len(),
        3
    );
    assert_eq!(
        instructions(&[0xc4, 0x15, 0x00, 0xb8, 0x57, 0xb1])
            .unwrap()
            .len(),
        3
    );
    assert!(instructions(&[0xc4, 0xb8, 0, 0]).is_err());
    assert!(instructions(&[0xa7, 0, 1, 0xb1]).is_err());
    // Valid branch target, but a non-linear wrapper is an explicit frontier.
    let branch = with_callback_code(&[0x03, 0x99, 0, 3, 0x07], BRIDGE, ABI);
    assert!(
        branch
            .callback_call_sites(BRIDGE, ABI)
            .unwrap_err()
            .contains("branch/handler")
    );
    let mut handler = header;
    handler.methods[0].code.as_mut().unwrap().exception_handlers = 1;
    assert!(handler.callback_call_sites(BRIDGE, ABI).is_err());
}
#[test]
fn switch_widths_are_checked_at_instruction_boundaries() {
    let mut table = vec![0xaa, 0, 0, 0];
    table.extend(20i32.to_be_bytes());
    table.extend(0i32.to_be_bytes());
    table.extend(0i32.to_be_bytes());
    table.extend(20i32.to_be_bytes());
    table.push(0xb1);
    assert_eq!(instructions(&table).unwrap().len(), 2);
    for end in 1..20 {
        assert!(instructions(&table[..end]).is_err(), "table {end}");
    }
    let mut lookup = vec![0xab, 0, 0, 0];
    lookup.extend(20i32.to_be_bytes());
    lookup.extend(1i32.to_be_bytes());
    lookup.extend(0x00b80000i32.to_be_bytes());
    lookup.extend(20i32.to_be_bytes());
    lookup.push(0xb1);
    assert_eq!(instructions(&lookup).unwrap().len(), 2);
    assert!(instructions(&lookup[..19]).is_err());
}

fn code_attribute_fixture(duplicate: bool) -> Vec<u8> {
    let mut out = Vec::new();
    int(&mut out, 0xcafebabe);
    short(&mut out, 0);
    short(&mut out, 63);
    short(&mut out, 8);
    text(&mut out, "fixture/Code");
    out.push(7);
    short(&mut out, 1);
    text(&mut out, "java/lang/Object");
    out.push(7);
    short(&mut out, 3);
    text(&mut out, "run");
    text(&mut out, "()V");
    text(&mut out, "Code");
    short(&mut out, 0x21);
    short(&mut out, 2);
    short(&mut out, 4);
    short(&mut out, 0);
    short(&mut out, 0);
    short(&mut out, 1);
    short(&mut out, 0x0009);
    short(&mut out, 5);
    short(&mut out, 6);
    short(&mut out, if duplicate { 2 } else { 1 });
    for _ in 0..if duplicate { 2 } else { 1 } {
        short(&mut out, 7);
        int(&mut out, 13);
        short(&mut out, 0);
        short(&mut out, 0);
        int(&mut out, 1);
        out.push(0xb1);
        short(&mut out, 0);
        short(&mut out, 0);
    }
    short(&mut out, 0);
    out
}
#[test]
fn actual_code_attribute_is_optional_metadata_but_consumed_bytes_are_bounded() {
    assert!(parse(&fixture()).unwrap().methods()[0].code().is_none());
    let bytes = code_attribute_fixture(false);
    let header = parse(&bytes).unwrap();
    assert_eq!(header.methods()[0].code().unwrap().bytes(), &[0xb1]);
    assert!(header.callback_call_sites(BRIDGE, ABI).unwrap().is_empty());
    for end in 0..bytes.len() {
        assert!(parse(&bytes[..end]).is_err(), "Code truncated at {end}");
    }
    assert!(parse(&code_attribute_fixture(true)).is_err());
}
