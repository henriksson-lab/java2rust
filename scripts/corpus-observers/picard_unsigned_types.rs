use translated::UnsignedTypeUtil;

fn main() {
    for bits in u8::MIN..=u8::MAX {
        let value = bits as i8;
        println!(
            "byte={bits},{},{}",
            UnsignedTypeUtil::u_byte_to_int(value),
            UnsignedTypeUtil::u_byte_to_short(value)
        );
    }
    for bits in u16::MIN..=u16::MAX {
        println!(
            "short={bits},{}",
            UnsignedTypeUtil::u_short_to_int(bits as i16)
        );
    }
    for value in [
        0,
        1,
        0x7fff,
        0x8000,
        0xffff,
        0x10000,
        0x1234_5678,
        0x007f_ffff,
        0x0080_0000,
        0x3f80_0000,
        0x7f80_0000,
        0xff80_0000_u32 as i32,
        0x7fc1_2345,
        i32::MAX,
        i32::MIN,
        0x89ab_cdef_u32 as i32,
        -2,
        -1,
    ] {
        println!(
            "int={value},{},{:08x}",
            UnsignedTypeUtil::u_int_to_long(value),
            UnsignedTypeUtil::u_int_to_float(value).to_bits()
        );
    }
}
