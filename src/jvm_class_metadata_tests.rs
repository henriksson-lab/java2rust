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

/// Pure structural bytes: no verifier, JVM execution or SOURCE permission.
struct IndyFixture {
    bytes: Vec<u8>,
    pool_offsets: Vec<usize>,
    class_attribute_count: usize,
    bootstrap_body: usize,
    code_start: usize,
}
fn indy_fixture() -> IndyFixture {
    fn utf_entry(value: &str) -> Vec<u8> {
        let mut v = vec![];
        text(&mut v, value);
        v
    }
    fn pair(tag: u8, a: u16, b: u16) -> Vec<u8> {
        let mut v = vec![tag];
        short(&mut v, a);
        short(&mut v, b);
        v
    }
    fn one(tag: u8, a: u16) -> Vec<u8> {
        let mut v = vec![tag];
        short(&mut v, a);
        v
    }
    let entries = vec![
        utf_entry("fixture/Owner"),
        one(7, 1),
        utf_entry("java/lang/Object"),
        one(7, 3),
        utf_entry("metafactory"),
        utf_entry(
            "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;",
        ),
        pair(12, 5, 6),
        utf_entry("java/lang/invoke/LambdaMetafactory"),
        one(7, 8),
        pair(10, 9, 7),
        vec![15, 6, 0, 10],
        utf_entry("()Ljava/lang/Object;"),
        one(16, 12),
        utf_entry("lambda$factory$0"),
        utf_entry("()Ljava/lang/String;"),
        pair(12, 14, 15),
        pair(10, 2, 16),
        vec![15, 6, 0, 17],
        one(16, 15),
        utf_entry("get"),
        utf_entry("()Ljava/util/function/Supplier;"),
        pair(12, 20, 21),
        pair(18, 0, 22),
        utf_entry("BootstrapMethods"),
        utf_entry("factory"),
        utf_entry("Code"),
        vec![3, 0, 0, 0, 42],
        utf_entry("dynamicValue"),
        utf_entry("Ljava/lang/String;"),
        pair(12, 28, 29),
        pair(17, 0, 30),
    ];
    let mut bytes = vec![];
    int(&mut bytes, 0xcafebabe);
    short(&mut bytes, 0);
    short(&mut bytes, 63);
    short(&mut bytes, (entries.len() + 1) as u16);
    let mut pool_offsets = vec![0];
    for entry in entries {
        pool_offsets.push(bytes.len());
        bytes.extend(entry);
    }
    short(&mut bytes, 0x21);
    short(&mut bytes, 2);
    short(&mut bytes, 4);
    short(&mut bytes, 0);
    short(&mut bytes, 0);
    short(&mut bytes, 2);
    // A structural native implementation header, then a real factory Code site.
    short(&mut bytes, 0x109);
    short(&mut bytes, 14);
    short(&mut bytes, 15);
    short(&mut bytes, 0);
    short(&mut bytes, 9);
    short(&mut bytes, 25);
    short(&mut bytes, 21);
    short(&mut bytes, 1);
    short(&mut bytes, 26);
    int(&mut bytes, 18);
    short(&mut bytes, 1);
    short(&mut bytes, 0);
    int(&mut bytes, 6);
    let code_start = bytes.len();
    bytes.extend([0xba, 0, 23, 0, 0, 0xb0]);
    short(&mut bytes, 0);
    short(&mut bytes, 0);
    let class_attribute_count = bytes.len();
    short(&mut bytes, 1);
    short(&mut bytes, 24);
    int(&mut bytes, 12);
    let bootstrap_body = bytes.len();
    short(&mut bytes, 1);
    short(&mut bytes, 11);
    short(&mut bytes, 3);
    short(&mut bytes, 13);
    short(&mut bytes, 18);
    short(&mut bytes, 19);
    IndyFixture {
        bytes,
        pool_offsets,
        class_attribute_count,
        bootstrap_body,
        code_start,
    }
}
#[test]
fn invokedynamic_retains_bootstrap_handle_instantiated_types_and_exact_code_site() {
    let fixture = indy_fixture();
    let header = parse(&fixture.bytes).unwrap();
    assert_eq!(header.bootstrap_method_count(), 1);
    let sites = header
        .invoke_dynamic_sites("factory", "()Ljava/util/function/Supplier;")
        .unwrap();
    assert_eq!(sites.len(), 1);
    let site = &sites[0];
    assert_eq!((site.bci(), site.pool_index()), (0, 23));
    let dynamic = site.dynamic();
    assert_eq!(dynamic.name(), "get");
    assert_eq!(dynamic.descriptor(), "()Ljava/util/function/Supplier;");
    assert_eq!(dynamic.bootstrap_index(), 0);
    let bootstrap = dynamic.bootstrap();
    assert_eq!(bootstrap.handle().kind(), 6);
    let target = bootstrap.handle().member();
    assert_eq!(target.kind(), MemberReferenceKind::Method);
    assert_eq!(target.owner(), "java.lang.invoke.LambdaMetafactory");
    assert_eq!(target.name(), "metafactory");
    assert!(target.descriptor().ends_with("Ljava/lang/invoke/CallSite;"));
    assert_eq!(
        bootstrap.arguments()[0],
        BootstrapArgument::MethodType("()Ljava/lang/Object;".into())
    );
    let BootstrapArgument::MethodHandle(implementation) = &bootstrap.arguments()[1] else {
        panic!()
    };
    assert_eq!(implementation.kind(), 6);
    assert_eq!(implementation.member().owner(), "fixture.Owner");
    assert_eq!(implementation.member().name(), "lambda$factory$0");
    assert_eq!(
        bootstrap.arguments()[2],
        BootstrapArgument::MethodType("()Ljava/lang/String;".into())
    );
    assert!(
        header.invoke_dynamic(31).is_err(),
        "condy is never an invocation"
    );
    let BootstrapArgument::Dynamic(constant) = header.bootstrap_argument(31).unwrap() else {
        panic!()
    };
    assert_eq!(constant.name(), "dynamicValue");
    assert_eq!(constant.descriptor(), "Ljava/lang/String;");
    assert_eq!(constant.bootstrap_index(), 0);
}
#[test]
fn consumed_bootstrap_references_reject_wrong_tags_descriptors_and_handle_kinds() {
    for (index, offset, value) in [(18, 1, 9), (18, 1, 8), (13, 2, 29), (23, 2, 1), (11, 1, 5)] {
        let mut fixture = indy_fixture();
        fixture.bytes[fixture.pool_offsets[index] + offset] = value;
        let header = parse(&fixture.bytes).unwrap();
        assert!(
            header.invoke_dynamic(23).is_err(),
            "pool{index}+{offset}={value}"
        );
    }
    let mut fixture = indy_fixture();
    // UTF8 is not a loadable bootstrap argument; tag18 is not condy either.
    fixture.bytes[fixture.bootstrap_body + 6..fixture.bootstrap_body + 8]
        .copy_from_slice(&3u16.to_be_bytes());
    assert!(parse(&fixture.bytes).unwrap().invoke_dynamic(23).is_err());
    fixture.bytes[fixture.bootstrap_body + 6..fixture.bootstrap_body + 8]
        .copy_from_slice(&23u16.to_be_bytes());
    assert!(parse(&fixture.bytes).unwrap().invoke_dynamic(23).is_err());
}
#[test]
fn bootstrap_attribute_duplicates_truncation_and_invokedynamic_reserved_bytes_fail_closed() {
    let fixture = indy_fixture();
    for end in fixture.bootstrap_body..fixture.bytes.len() {
        assert!(parse(&fixture.bytes[..end]).is_err());
    }
    let mut duplicate = fixture.bytes.clone();
    duplicate[fixture.class_attribute_count..fixture.class_attribute_count + 2]
        .copy_from_slice(&2u16.to_be_bytes());
    duplicate.extend_from_slice(&fixture.bytes[fixture.class_attribute_count + 2..]);
    assert!(
        parse(&duplicate)
            .unwrap_err()
            .contains("duplicate BootstrapMethods")
    );
    let mut fixture = indy_fixture();
    fixture.bytes[fixture.code_start + 4] = 1;
    assert!(
        parse(&fixture.bytes)
            .unwrap()
            .invoke_dynamic_sites("factory", "()Ljava/util/function/Supplier;")
            .is_err()
    );
}
#[test]
fn unused_method_handle_and_method_type_targets_remain_opaque_until_consumed() {
    let mut fixture = indy_fixture();
    fixture.bytes[fixture.pool_offsets[18] + 2..fixture.pool_offsets[18] + 4]
        .copy_from_slice(&0u16.to_be_bytes());
    fixture.bytes[fixture.pool_offsets[13] + 1..fixture.pool_offsets[13] + 3]
        .copy_from_slice(&0u16.to_be_bytes());
    let header = parse(&fixture.bytes).unwrap();
    assert!(header.method_handle(18).is_err());
    assert!(header.method_type(13).is_err());
    assert!(header.invoke_dynamic(23).is_err());
}
#[test]
fn method_handle_field_and_interface_kinds_follow_consumed_tag_and_version_rules() {
    let mut fixture = indy_fixture();
    fixture.bytes[fixture.pool_offsets[17]] = 9; // Fieldref
    fixture.bytes[fixture.pool_offsets[16] + 3..fixture.pool_offsets[16] + 5]
        .copy_from_slice(&29u16.to_be_bytes()); // genuine field descriptor, not ()String
    fixture.bytes[fixture.pool_offsets[18] + 1] = 1; // REF_getField
    let field = parse(&fixture.bytes).unwrap().method_handle(18).unwrap();
    assert_eq!(field.member().kind(), MemberReferenceKind::Field);
    assert_eq!(field.member().descriptor(), "Ljava/lang/String;");
    let mut fixture = indy_fixture();
    fixture.bytes[fixture.pool_offsets[17]] = 11; // InterfaceMethodref
    fixture.bytes[6..8].copy_from_slice(&51u16.to_be_bytes());
    assert!(parse(&fixture.bytes).unwrap().method_handle(18).is_err());
    fixture.bytes[6..8].copy_from_slice(&52u16.to_be_bytes());
    let interface = parse(&fixture.bytes).unwrap().method_handle(18).unwrap();
    assert_eq!(
        interface.member().kind(),
        MemberReferenceKind::InterfaceMethod
    );
    fixture.bytes[fixture.pool_offsets[18] + 1] = 9; // REF_invokeInterface
    assert_eq!(
        parse(&fixture.bytes)
            .unwrap()
            .method_handle(18)
            .unwrap()
            .kind(),
        9
    );
}
