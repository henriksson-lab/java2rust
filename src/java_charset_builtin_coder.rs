// Nullable destination views defer dereferencing until the same selected
// array/buffer loop operation as Java. Empty Unicode loops never touch dst.
struct JavaCoderByteOutput<'a> {
    input: &'a CharBuffer,
    value: Option<&'a JavaNioByteBuffer>,
    profile: JavaBuiltinCoderProfile,
}
impl JavaCoderByteOutput<'_> {
    fn has_array(&self) -> Result<bool, JavaException> {
        self.value.map(|v| v.has_array()).ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.ByteBuffer.hasArray()\" because \"dst\" is null",
            )
        })
    }
    fn remaining(&self) -> Result<i32, JavaException> {
        self.value.map(|v| v.remaining()).ok_or_else(|| {
            java_coder_null(
                if matches!(
                    self.profile,
                    JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1
                ) {
                    "Cannot invoke \"java.nio.ByteBuffer.hasRemaining()\" because \"dst\" is null"
                } else {
                    "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"dst\" is null"
                },
            )
        })
    }
    fn remaining_for(&self, point: u32, consumed: i32) -> Result<i32, JavaException> {
        if self.value.is_none() && self.profile == JavaBuiltinCoderProfile::Utf8 {
            // UTF8's buffer loop reads its first source unit before querying
            // destination capacity and has no finally rollback on exceptions.
            self.input.set_position(self.input.position() + consumed)?;
            return Err(java_coder_null(if point < 128 {
                "Cannot invoke \"java.nio.ByteBuffer.hasRemaining()\" because \"dst\" is null"
            } else {
                "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"dst\" is null"
            }));
        }
        self.remaining()
    }
    fn put(&self, value: i8) -> Result<(), JavaException> {
        self.value
            .ok_or_else(|| {
                java_coder_null(
                    "Cannot invoke \"java.nio.ByteBuffer.put(byte)\" because \"dst\" is null",
                )
            })?
            .put(value)
            .map(|_| ())
    }
}
struct JavaCoderCharOutput<'a> {
    input: &'a JavaNioByteBuffer,
    value: Option<&'a CharBuffer>,
    profile: JavaBuiltinCoderProfile,
}
impl JavaCoderCharOutput<'_> {
    fn has_array(&self) -> Result<bool, JavaException> {
        self.value.map(|v| !v.is_read_only()).ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.CharBuffer.hasArray()\" because \"dst\" is null",
            )
        })
    }
    fn is_read_only(&self) -> Result<bool, JavaException> {
        self.value.map(|v| v.is_read_only()).ok_or_else(|| {
            java_coder_null(
                "Cannot invoke \"java.nio.CharBuffer.hasArray()\" because \"dst\" is null",
            )
        })
    }
    fn remaining(&self) -> Result<i32, JavaException> {
        if let Some(value) = self.value {
            return Ok(value.remaining());
        }
        if self.profile == JavaBuiltinCoderProfile::Utf8 {
            self.input.set_position(self.input.position() + 1)?;
        }
        Err(java_coder_null(
            if matches!(
                self.profile,
                JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1
            ) {
                "Cannot invoke \"java.nio.CharBuffer.hasRemaining()\" because \"dst\" is null"
            } else {
                "Cannot invoke \"java.nio.CharBuffer.remaining()\" because \"dst\" is null"
            },
        ))
    }
    fn remaining_for(&self, length: i32) -> Result<i32, JavaException> {
        if self.value.is_none() && self.profile.is_utf16() && length == 1 {
            return Err(java_coder_null(
                "Cannot invoke \"java.nio.CharBuffer.hasRemaining()\" because \"dst\" is null",
            ));
        }
        self.remaining()
    }
    fn put_char(&self, value: JavaCodeUnit) -> Result<(), JavaException> {
        self.value
            .ok_or_else(|| {
                java_coder_null(
                    "Cannot invoke \"java.nio.CharBuffer.put(char)\" because \"dst\" is null",
                )
            })?
            .put_char(value)
            .map(|_| ())
    }
}
// Bounded REPORT loops for the six mandatory charsets. They inspect the actual
// owning buffers and preserve each selected JDK loop's cursor commit rules.
// Error actions/replacement and end-of-input are handled by the base drivers.
#[derive(Clone, Debug)]
struct JavaBuiltinEncoderKernel {
    mark_pending: bool,
}
impl JavaBuiltinEncoderKernel {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        Self {
            mark_pending: profile == JavaBuiltinCoderProfile::Utf16,
        }
    }
}
#[derive(Clone, Debug)]
struct JavaBuiltinDecoderKernel {
    order: Option<bool>,
}
impl JavaBuiltinDecoderKernel {
    fn new(profile: JavaBuiltinCoderProfile) -> Self {
        Self {
            order: match profile {
                JavaBuiltinCoderProfile::Utf16 => None,
                JavaBuiltinCoderProfile::Utf16Le => Some(true),
                _ => Some(false),
            },
        }
    }
}
fn java_builtin_encode_loop(
    profile: JavaBuiltinCoderProfile,
    kernel: &mut JavaBuiltinEncoderKernel,
    input: Option<&CharBuffer>,
    output: Option<&JavaNioByteBuffer>,
) -> Result<JavaCoderResult, JavaException> {
    let input = input.ok_or_else(|| {
        java_coder_null(if profile.is_utf16() {
            "Cannot invoke \"java.nio.CharBuffer.position()\" because \"src\" is null"
        } else {
            "Cannot invoke \"java.nio.CharBuffer.hasArray()\" because \"src\" is null"
        })
    })?;
    let output = JavaCoderByteOutput {
        input,
        value: output,
        profile,
    };
    if !profile.is_utf16() && !input.is_read_only() {
        output.has_array()?;
    }
    if kernel.mark_pending && input.has_remaining() {
        if output.remaining()? < 2 {
            return Ok(JavaCoderResult::OVERFLOW);
        }
        output.put(0xfeu8 as i8)?;
        output.put(0xffu8 as i8)?;
        kernel.mark_pending = false;
    }
    while input.has_remaining() {
        // The ASCII/Latin1 heap-array fast loops exhaust destination capacity
        // before asking the surrogate parser about the next source unit.
        if matches!(
            profile,
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1
        ) && !input.is_read_only()
            && output.has_array()?
            && output.remaining()? == 0
        {
            return Ok(JavaCoderResult::OVERFLOW);
        }
        let position = input.position();
        let first = input.get_index(position)?.as_u16();
        let (point, count) = if (0xd800..=0xdbff).contains(&first) {
            if input.remaining() < 2 {
                return Ok(JavaCoderResult::UNDERFLOW);
            }
            let second = input.get_index(position + 1)?.as_u16();
            if !(0xdc00..=0xdfff).contains(&second) {
                return Ok(java_coder_malformed(1));
            }
            (
                0x10000 + (((first as u32 - 0xd800) << 10) | (second as u32 - 0xdc00)),
                2,
            )
        } else if (0xdc00..=0xdfff).contains(&first) {
            return Ok(java_coder_malformed(1));
        } else {
            (first as u32, 1)
        };
        let mut bytes = [0u8; 4];
        let length = match profile {
            JavaBuiltinCoderProfile::UsAscii | JavaBuiltinCoderProfile::Iso8859_1 => {
                let maximum = if profile == JavaBuiltinCoderProfile::UsAscii {
                    0x7f
                } else {
                    0xff
                };
                if point > maximum {
                    return Ok(java_coder_unmappable(count));
                }
                bytes[0] = point as u8;
                1
            }
            JavaBuiltinCoderProfile::Utf8 => {
                if point < 0x80 {
                    bytes[0] = point as u8;
                    1
                } else if point < 0x800 {
                    bytes[0] = 0xc0 | (point >> 6) as u8;
                    bytes[1] = 0x80 | (point & 63) as u8;
                    2
                } else if point < 0x10000 {
                    bytes[0] = 0xe0 | (point >> 12) as u8;
                    bytes[1] = 0x80 | ((point >> 6) & 63) as u8;
                    bytes[2] = 0x80 | (point & 63) as u8;
                    3
                } else {
                    bytes[0] = 0xf0 | (point >> 18) as u8;
                    bytes[1] = 0x80 | ((point >> 12) & 63) as u8;
                    bytes[2] = 0x80 | ((point >> 6) & 63) as u8;
                    bytes[3] = 0x80 | (point & 63) as u8;
                    4
                }
            }
            _ => {
                let little = profile == JavaBuiltinCoderProfile::Utf16Le;
                let a = if little {
                    first.to_le_bytes()
                } else {
                    first.to_be_bytes()
                };
                bytes[..2].copy_from_slice(&a);
                if count == 2 {
                    let second = input.get_index(position + 1)?.as_u16();
                    let b = if little {
                        second.to_le_bytes()
                    } else {
                        second.to_be_bytes()
                    };
                    bytes[2..].copy_from_slice(&b);
                    4
                } else {
                    2
                }
            }
        };
        if output.remaining_for(point, count)? < length as i32 {
            return Ok(JavaCoderResult::OVERFLOW);
        }
        // UnicodeEncoder commits its saved input mark before destination
        // writes; its finally block retains that mark even on ReadOnlyBuffer.
        // The byte-oriented encoders commit only after a successful write.
        let precommit = profile.is_utf16()
            || (profile == JavaBuiltinCoderProfile::Utf8
                && (input.is_read_only() || output.value.is_some_and(|v| !v.has_array())));
        if precommit {
            input.set_position(position + count)?;
        }
        for byte in &bytes[..length] {
            output.put(*byte as i8)?;
        }
        if !precommit {
            input.set_position(position + count)?;
        }
    }
    Ok(JavaCoderResult::UNDERFLOW)
}
fn java_builtin_decode_loop(
    profile: JavaBuiltinCoderProfile,
    kernel: &mut JavaBuiltinDecoderKernel,
    input: Option<&JavaNioByteBuffer>,
    output: Option<&CharBuffer>,
) -> Result<JavaCoderResult, JavaException> {
    let input = input.ok_or_else(|| {
        java_coder_null(if profile.is_utf16() {
            "Cannot invoke \"java.nio.ByteBuffer.position()\" because \"src\" is null"
        } else {
            "Cannot invoke \"java.nio.ByteBuffer.hasArray()\" because \"src\" is null"
        })
    })?;
    let output = JavaCoderCharOutput {
        input,
        value: output,
        profile,
    };
    if !profile.is_utf16() && input.has_array() {
        output.has_array()?;
    }
    while input.has_remaining() {
        let position = input.position();
        let available = input.remaining();
        let byte = |offset: i32| -> Result<u8, JavaException> {
            input.get_at(position + offset).map(|v| v as u8)
        };
        let first = byte(0)?;
        let mut units = [0u16; 2];
        let (count, length) = match profile {
            JavaBuiltinCoderProfile::UsAscii => {
                if input.has_array() && !output.is_read_only()? && output.remaining()? == 0 {
                    return Ok(JavaCoderResult::OVERFLOW);
                }
                if first >= 128 {
                    return Ok(java_coder_malformed(1));
                }
                units[0] = first as u16;
                (1, 1)
            }
            JavaBuiltinCoderProfile::Iso8859_1 => {
                units[0] = first as u16;
                (1, 1)
            }
            JavaBuiltinCoderProfile::Utf8 => {
                if first < 128 {
                    units[0] = first as u16;
                    (1, 1)
                } else {
                    let expected = if (0xc2..=0xdf).contains(&first) {
                        2
                    } else if (0xe0..=0xef).contains(&first) {
                        3
                    } else if (0xf0..=0xf4).contains(&first) {
                        4
                    } else {
                        return Ok(java_coder_malformed(1));
                    };
                    if available < 2 {
                        return Ok(JavaCoderResult::UNDERFLOW);
                    }
                    // A two-byte sequence with a full destination is not
                    // inspected further by either JDK UTF8 loop.
                    if expected == 2 && output.remaining()? == 0 {
                        return Ok(JavaCoderResult::OVERFLOW);
                    }
                    let second = byte(1)?;
                    if second & 0xc0 != 0x80
                        || (first == 0xe0 && second < 0xa0)
                        || (first == 0xf0 && second < 0x90)
                        || (first == 0xf4 && second >= 0x90)
                    {
                        return Ok(java_coder_malformed(1));
                    }
                    if expected == 2 {
                        units[0] = (((first & 31) as u16) << 6) | (second & 63) as u16;
                        (2, 1)
                    } else {
                        if available < 3 {
                            return Ok(JavaCoderResult::UNDERFLOW);
                        }
                        if expected == 3 && output.remaining()? == 0 {
                            return Ok(JavaCoderResult::OVERFLOW);
                        }
                        let third = byte(2)?;
                        if third & 0xc0 != 0x80 {
                            return Ok(java_coder_malformed(2));
                        }
                        if expected == 3 {
                            let unit = (((first & 15) as u16) << 12)
                                | (((second & 63) as u16) << 6)
                                | (third & 63) as u16;
                            if (0xd800..=0xdfff).contains(&unit) {
                                return Ok(java_coder_malformed(3));
                            }
                            units[0] = unit;
                            (3, 1)
                        } else {
                            // JDK tests an available prefix before deciding
                            // overflow, but does not inspect byte4 without room.
                            if available < 4 {
                                return Ok(JavaCoderResult::UNDERFLOW);
                            }
                            if output.remaining()? < 2 {
                                return Ok(JavaCoderResult::OVERFLOW);
                            }
                            let fourth = byte(3)?;
                            if fourth & 0xc0 != 0x80 {
                                return Ok(java_coder_malformed(3));
                            }
                            let point = (((first & 7) as u32) << 18)
                                | (((second & 63) as u32) << 12)
                                | (((third & 63) as u32) << 6)
                                | (fourth & 63) as u32;
                            units[0] = 0xd800 | ((point - 0x10000) >> 10) as u16;
                            units[1] = 0xdc00 | ((point - 0x10000) & 1023) as u16;
                            (4, 2)
                        }
                    }
                }
            }
            _ => {
                if available < 2 {
                    return Ok(JavaCoderResult::UNDERFLOW);
                }
                let second = byte(1)?;
                if kernel.order.is_none() {
                    if first == 0xfe && second == 0xff {
                        kernel.order = Some(false);
                        input.set_position(position + 2)?;
                        continue;
                    }
                    if first == 0xff && second == 0xfe {
                        kernel.order = Some(true);
                        input.set_position(position + 2)?;
                        continue;
                    }
                    kernel.order = Some(false);
                }
                let little = kernel.order.expect("native UTF16 byte order established");
                let unit = if little {
                    u16::from_le_bytes([first, second])
                } else {
                    u16::from_be_bytes([first, second])
                };
                if (0xd800..=0xdbff).contains(&unit) {
                    if available < 4 {
                        return Ok(JavaCoderResult::UNDERFLOW);
                    }
                    let next = if little {
                        u16::from_le_bytes([byte(2)?, byte(3)?])
                    } else {
                        u16::from_be_bytes([byte(2)?, byte(3)?])
                    };
                    if !(0xdc00..=0xdfff).contains(&next) {
                        return Ok(java_coder_malformed(4));
                    }
                    units[0] = unit;
                    units[1] = next;
                    (4, 2)
                } else if (0xdc00..=0xdfff).contains(&unit) {
                    return Ok(java_coder_malformed(2));
                } else {
                    units[0] = unit;
                    (2, 1)
                }
            }
        };
        if output.remaining_for(length)? < length {
            return Ok(JavaCoderResult::OVERFLOW);
        }
        // UnicodeDecoder advances its saved mark before either destination
        // write, including the first write of a surrogate pair.
        let precommit = profile.is_utf16()
            || (profile == JavaBuiltinCoderProfile::Utf8
                && (!input.has_array() || output.value.is_some_and(|v| v.is_read_only())));
        if precommit {
            input.set_position(position + count)?;
        }
        for unit in &units[..length as usize] {
            output.put_char(JavaCodeUnit(*unit))?;
        }
        if !precommit {
            input.set_position(position + count)?;
        }
    }
    Ok(JavaCoderResult::UNDERFLOW)
}
