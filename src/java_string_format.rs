fn java_format_scientific(value: f64, precision: usize, uppercase: bool) -> String {
    if value.is_nan() {
        return if uppercase { "NAN" } else { "NaN" }.to_string();
    }
    if value.is_infinite() {
        let infinity = if uppercase { "INFINITY" } else { "Infinity" };
        return if value.is_sign_negative() {
            format!("-{infinity}")
        } else {
            infinity.to_string()
        };
    }
    let rendered = if uppercase {
        format!("{:.*E}", precision, value)
    } else {
        format!("{:.*e}", precision, value)
    };
    let Some((mantissa, exponent)) = rendered.rsplit_once(['e', 'E']) else {
        return rendered;
    };
    let exponent = exponent.parse::<i32>().unwrap_or(0);
    let marker = if uppercase { 'E' } else { 'e' };
    format!("{mantissa}{marker}{exponent:+03}")
}

fn java_format_argument(value: &str, directive: &str, conversion: char) -> String {
    let precision = directive.split_once('.').and_then(|(_, suffix)| {
        suffix
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect::<String>()
            .parse::<usize>()
            .ok()
    });
    match conversion {
        'f' | 'F' => value
            .parse::<f64>()
            .map(|number| {
                if number.is_nan() {
                    "NaN".to_string()
                } else if number.is_infinite() {
                    if number.is_sign_negative() {
                        "-Infinity".to_string()
                    } else {
                        "Infinity".to_string()
                    }
                } else {
                    format!("{:.*}", precision.unwrap_or(6), number)
                }
            })
            .unwrap_or_else(|_| value.to_string()),
        'e' => value
            .parse::<f64>()
            .map(|number| java_format_scientific(number, precision.unwrap_or(6), false))
            .unwrap_or_else(|_| value.to_string()),
        'E' => value
            .parse::<f64>()
            .map(|number| java_format_scientific(number, precision.unwrap_or(6), true))
            .unwrap_or_else(|_| value.to_string()),
        'x' => value
            .parse::<i128>()
            .map(|number| format!("{number:x}"))
            .unwrap_or_else(|_| value.to_string()),
        'X' => value
            .parse::<i128>()
            .map(|number| format!("{number:X}"))
            .unwrap_or_else(|_| value.to_string()),
        'o' => value
            .parse::<i128>()
            .map(|number| format!("{number:o}"))
            .unwrap_or_else(|_| value.to_string()),
        'S' => value.to_uppercase(),
        'B' => value.to_uppercase(),
        _ => value.to_string(),
    }
}

fn java_format_text_argument(value: &JavaUtf16, directive: &str, conversion: char) -> JavaUtf16 {
    if matches!(conversion, 'S' | 'B') {
        let mut output = Vec::new();
        for point in std::char::decode_utf16(value.units().iter().copied()) {
            match point {
                Ok(point) => {
                    let mapped = java_format_argument(&point.to_string(), directive, conversion);
                    output.extend(mapped.encode_utf16());
                }
                Err(error) => output.push(error.unpaired_surrogate()),
            }
        }
        return JavaUtf16::from_units(output);
    }
    if matches!(conversion, 'f' | 'F' | 'e' | 'E' | 'x' | 'X' | 'o') {
        // Numeric tokens are scalar text. Ordinary text directives never need
        // this projection, and malformed text is never replaced or truncated.
        if let Ok(scalar) = value.scalar_string() {
            return JavaUtf16::from_scalar(&java_format_argument(&scalar, directive, conversion));
        }
    }
    value.clone()
}

pub enum JavaFormatArgument {
    Text(JavaUtf16),
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
}

impl JavaFormatArgument {
    fn render(self, directive: &str, conversion: char, decimal_zero: u16) -> JavaUtf16 {
        let (signed, unsigned) = match self {
            Self::Text(text) => return java_format_text_argument(&text, directive, conversion),
            Self::Byte(value) => (i64::from(value), u64::from(value as u8)),
            Self::Short(value) => (i64::from(value), u64::from(value as u16)),
            Self::Int(value) => (i64::from(value), u64::from(value as u32)),
            Self::Long(value) => (value, value as u64),
        };
        let converted = match conversion {
            'd' => {
                let digits = signed.to_string();
                let units = digits.bytes().map(|byte| {
                    if byte.is_ascii_digit() {
                        decimal_zero + u16::from(byte - b'0')
                    } else {
                        u16::from(byte)
                    }
                }).collect();
                return JavaUtf16::from_units(units);
            }
            'x' => format!("{unsigned:x}"),
            'X' => format!("{unsigned:X}"),
            'o' => format!("{unsigned:o}"),
            _ => java_format_argument(&signed.to_string(), directive, conversion),
        };
        JavaUtf16::from_scalar(&converted)
    }
}

pub fn java_string_format<S: JavaTextView, A: JavaTextView>(
    template: S,
    args: Vec<A>,
) -> JavaFormatString {
    java_string_format_with_counted_arguments(template, Some(args.len()), |index| {
        Ok(args[index as usize].java_text_view().into_owned())
    })
    .unwrap_or_else(|error| std::panic::panic_any(error))
}

// Request an argument only at its directive; no array read loan crosses display.
pub fn java_string_format_with_arguments<S: JavaTextView, A: JavaTextView, E>(
    template: S,
    mut argument: impl std::ops::FnMut(i32) -> Result<A, E>,
) -> Result<JavaFormatString, E>
where
    E: From<JavaException>,
{
    java_string_format_kernel(template, |index, _directive| argument(index),
        |value, directive, conversion| java_format_text_argument(&value.java_text_view(), directive, conversion))
}

pub fn java_string_format_with_counted_arguments<S: JavaTextView, A: JavaTextView>(
    template: S,
    count: Option<usize>,
    mut argument: impl std::ops::FnMut(i32) -> Result<A, JavaException>,
) -> Result<JavaFormatString, JavaException> {
    java_string_format_kernel(template, |index, directive| {
        if count.is_some_and(|count| index as usize >= count) {
            return Err(java_format_missing_argument(directive));
        }
        argument(index)
    }, |value, directive, conversion| java_format_text_argument(&value.java_text_view(), directive, conversion))
}

pub fn java_string_format_with_counted_arguments_typed<S: JavaTextView>(
    template: S,
    count: usize,
    argument: impl FnMut(i32) -> Result<JavaFormatArgument, JavaException>,
) -> Result<JavaFormatString, JavaException> {
    java_string_format_with_counted_arguments_typed_in_locale(template, count, 0x30, argument)
}

pub(crate) fn java_string_format_with_counted_arguments_typed_in_locale<S: JavaTextView>(
    template: S,
    count: usize,
    decimal_zero: u16,
    mut argument: impl FnMut(i32) -> Result<JavaFormatArgument, JavaException>,
) -> Result<JavaFormatString, JavaException> {
    java_string_format_kernel(template, |index, directive| {
        if index as usize >= count {
            return Err(java_format_missing_argument(directive));
        }
        argument(index)
    }, |value, directive, conversion| value.render(directive, conversion, decimal_zero))
}

fn java_format_missing_argument(directive: &[u16]) -> JavaException {
    let mut message = JavaUtf16::from_scalar("Format specifier '%");
    message.push_text(&JavaUtf16::from_units(directive.to_vec()));
    message.push_text(&JavaUtf16::from_scalar("'"));
    JavaException::new(
        "MissingFormatArgumentException",
        java_format_finish_text(message),
    )
}

// An index is distinct from width: only leading decimal digits followed by
// '$' select explicitly. '<' reuses the previous selection, including when a
// valid explicit index is also written. Invalid explicit indices still fail
// before that relative selection, as Java's parser does.
fn java_format_explicit_argument(directive: &[u16]) -> Result<Option<i32>, JavaException> {
    let digits = directive
        .iter()
        .take_while(|unit| **unit >= b'0' as u16 && **unit <= b'9' as u16)
        .count();
    let indexed = digits > 0 && directive.get(digits) == Some(&(b'$' as u16));
    Ok(if indexed {
        let mut value = Some(0i32);
        for unit in &directive[..digits] {
            value = value
                .and_then(|value| value.checked_mul(10))
                .and_then(|value| value.checked_add((unit - b'0' as u16) as i32));
        }
        let Some(value) = value else {
            return Err(JavaException::new(
                "java.util.IllegalFormatArgumentIndexException",
                "Format argument index: (not representable as int)",
            ));
        };
        if value == 0 {
            return Err(JavaException::new(
                "java.util.IllegalFormatArgumentIndexException",
                "Illegal format argument index = 0",
            ));
        }
        Some(value - 1)
    } else {
        None
    })
}

// Formatter parses the entire template before printing any argument. Keep
// index syntax errors in that phase, while missing previous/actual arguments
// remain rendering errors. This pass does not read or display an argument.
fn java_format_validate_argument_indices(template: &[u16]) -> Result<(), JavaException> {
    let mut units = template.iter().copied().peekable();
    while let Some(unit) = units.next() {
        if unit != b'%' as u16 {
            continue;
        }
        if matches!(units.peek(), Some(unit) if *unit == b'%' as u16 || *unit == b'n' as u16) {
            units.next();
            continue;
        }
        let mut directive = Vec::new();
        while let Some(unit) = units.next() {
            directive.push(unit);
            if unit <= 0x7f && (unit as u8).is_ascii_alphabetic() {
                if matches!(
                    unit as u8 as char,
                    's' | 'S' | 'd' | 'b' | 'B' | 'c' | 'f' | 'F' | 'e' | 'E' | 'x' | 'X' | 'o'
                ) {
                    java_format_explicit_argument(&directive)?;
                }
                break;
            }
        }
    }
    Ok(())
}

fn java_format_select_argument(
    directive: &[u16],
    ordinary: &mut i32,
    previous: &mut Option<i32>,
) -> Result<i32, JavaException> {
    let explicit = java_format_explicit_argument(directive)?;
    let digits = directive
        .iter()
        .take_while(|unit| **unit >= b'0' as u16 && **unit <= b'9' as u16)
        .count();
    let indexed = digits > 0 && directive.get(digits) == Some(&(b'$' as u16));
    let flags = if indexed {
        &directive[digits + 1..]
    } else {
        directive
    };
    let relative = flags
        .iter()
        .take_while(|unit| matches!(**unit, 32 | 35 | 40 | 43 | 44 | 45 | 48 | 60))
        .any(|unit| *unit == b'<' as u16);
    let selected = if relative {
        previous.ok_or_else(|| java_format_missing_argument(flags))?
    } else if let Some(index) = explicit {
        index
    } else {
        let index = *ordinary;
        *ordinary = ordinary
            .checked_add(1)
            .ok_or_else(|| java_format_missing_argument(directive))?;
        index
    };
    *previous = Some(selected);
    Ok(selected)
}

fn java_string_format_kernel<S: JavaTextView, A, E>(
    template: S,
    mut argument: impl std::ops::FnMut(i32, &[u16]) -> Result<A, E>,
    mut render: impl FnMut(A, &str, char) -> JavaUtf16,
) -> Result<JavaFormatString, E>
where
    E: From<JavaException>,
{
    let template = template.java_text_view();
    java_format_validate_argument_indices(template.units()).map_err(E::from)?;
    let mut units = template.units().iter().copied().peekable();
    let mut out = Vec::with_capacity(template.units().len());
    let mut ordinary_index = 0i32;
    let mut previous_index = None;
    while let Some(unit) = units.next() {
        if unit != b'%' as u16 {
            out.push(unit);
            continue;
        }
        if units.peek() == Some(&(b'%' as u16)) {
            units.next();
            out.push(b'%' as u16);
            continue;
        }
        if units.peek() == Some(&(b'n' as u16)) {
            units.next();
            out.push(b'\n' as u16);
            continue;
        }
        let mut directive = Vec::new();
        while let Some(next) = units.next() {
            directive.push(next);
            if next <= 0x7f && (next as u8).is_ascii_alphabetic() {
                let conversion = next as u8 as char;
                if matches!(
                    conversion,
                    's' | 'S' | 'd' | 'b' | 'B' | 'c' | 'f' | 'F' | 'e' | 'E' | 'x' | 'X' | 'o'
                ) {
                    let selected = java_format_select_argument(
                        &directive,
                        &mut ordinary_index,
                        &mut previous_index,
                    )
                    .map_err(E::from)?;
                    // Re-read and re-render at every directive. A preceding
                    // Java toString may have changed this same array alias.
                    let value = argument(selected, &directive)?;
                    // Only ASCII belongs to the directive grammar. Keep a
                    // sentinel for non-scalar syntax instead of erasing it;
                    // literal spans and argument text retain their raw units.
                    let directive: String = directive
                        .iter()
                        .map(|unit| char::from_u32(*unit as u32).unwrap_or('\u{fffd}'))
                        .collect();
                    out.extend(render(value, &directive, conversion).units());
                } else {
                    out.push(b'%' as u16);
                    out.extend(&directive);
                }
                break;
            }
        }
    }
    Ok(java_format_finish_text(JavaUtf16::from_units(out)))
}
