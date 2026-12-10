use java_text_case_runtime::{locale::Locale, locale_defaults::Category};
use translated::{BlockCompressedFilePointerUtil as Pointer, JavaString};

fn text(value: JavaString) -> String {
    String::from_utf16(value.payload().units()).unwrap()
}

fn validation(label: &str, address: i64, offset: i32) {
    let error = Pointer::make_file_pointer_long_int(address, offset).unwrap_err();
    assert!(error.is_instance(&["java.lang.IllegalArgumentException"]));
    println!(
        "{label}={}|{}",
        error.get_class().get_name(),
        text(error.get_message().unwrap())
    );
}

fn main() {
    translated::java_native_process_install_classpath_properties(Vec::new()).unwrap();
    let defaults = &translated::java_native_process_bootstrap_result()
        .unwrap()
        .locales;
    defaults
        .set_category(Some(Category::Format), Some(Locale::US))
        .unwrap();
    let max = Pointer::make_file_pointer_long_int(Pointer::MAX_BLOCK_ADDRESS, Pointer::MAX_OFFSET)
        .unwrap();
    let sign = Pointer::make_file_pointer_long(1 << 47).unwrap();
    let early = Pointer::make_file_pointer_long_int(7, 42).unwrap();
    let adjacent = Pointer::make_file_pointer_long(8).unwrap();
    println!("max={max}|{}", text(Pointer::as_string(max).unwrap()));
    println!("signChange={}", text(Pointer::as_string(sign).unwrap()));
    println!("early={early}|{}", text(Pointer::as_string(early).unwrap()));
    println!(
        "addressOffset={}",
        text(Pointer::as_address_offset_string(max).unwrap())
    );
    println!(
        "fields={}|{}",
        Pointer::get_block_address(sign),
        Pointer::get_block_offset(max)
    );
    println!(
        "compare={}|{}|{}|{}",
        Pointer::compare(0, sign),
        Pointer::compare(sign, 0),
        Pointer::compare(sign, max),
        Pointer::compare(max, max)
    );
    println!(
        "adjacent={}|{}|{}|{}",
        Pointer::are_in_same_or_adjacent_blocks(early, early),
        Pointer::are_in_same_or_adjacent_blocks(early, adjacent),
        Pointer::are_in_same_or_adjacent_blocks(adjacent, early),
        Pointer::are_in_same_or_adjacent_blocks(max, 0)
    );
    println!(
        "shift={}|{}|{}",
        Pointer::shift(early, -7).unwrap(),
        Pointer::shift(early, 1).unwrap(),
        Pointer::shift(max, i64::MAX).unwrap()
    );
    let error = Pointer::shift(early, i64::MAX).unwrap_err();
    assert!(error.is_instance(&["java.lang.IllegalArgumentException"]));
    println!("shiftOverflow={}", text(error.get_message().unwrap()));
    validation("negativeOffset", -1, -1);
    validation("negativeAddress", -1, 0x10000);
    validation("largeOffset", 1 << 48, 0x10000);
    validation("largeAddress", 1 << 48, 0);
    let arabic = Locale::factory_resolved_parts(
        &[b'a' as u16, b'r' as u16],
        &[],
        &[b'E' as u16, b'G' as u16],
        &[],
        &[],
    );
    defaults
        .set_category(Some(Category::Format), Some(arabic))
        .unwrap();
    println!(
        "localizedDefault={}",
        text(Pointer::as_string(early).unwrap())
    );
    println!(
        "explicitUS={}",
        text(Pointer::as_address_offset_string(early).unwrap())
    );
}
