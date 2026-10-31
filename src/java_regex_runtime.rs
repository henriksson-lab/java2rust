// Shared regex kernel. Match spans and raw matching origins use UTF16 units.
#[derive(Debug, Clone)]
pub enum JavaRegexAtom {
    Literal(u32),
    Any,
    Digit,
    NonDigit,
    Whitespace,
    NonWhitespace,
    Word,
    NonWord,
    Class {
        negated: bool,
        ranges: Vec<(u32, u32)>,
    },
    Group {
        index: usize,
        alternatives: Vec<Vec<JavaRegexPiece>>,
    },
    Start,
    End,
}

#[derive(Debug, Clone)]
pub struct JavaRegexPiece {
    atom: JavaRegexAtom,
    min: usize,
    max: Option<usize>,
    quantified: bool,
}

#[derive(Debug, Clone, Default)]
pub struct JavaRegexMatch {
    start: usize,
    end: usize,
    groups: Vec<Option<(usize, usize)>>,
}

fn java_regex_first_match(
    pattern: &str,
    input: &str,
    require_full: bool,
) -> Option<(JavaRegexMatch, std::collections::BTreeMap<String, usize>)> {
    java_regex_first_match_from(pattern, input, require_full, 0)
}

// Keep the search origin separate from the input. In particular, an anchor
// still refers to the original input after a preceding match was consumed.
fn java_regex_first_match_from(
    pattern: &str,
    input: &str,
    require_full: bool,
    from: usize,
) -> Option<(JavaRegexMatch, std::collections::BTreeMap<String, usize>)> {
    let input_units = input.encode_utf16().collect::<Vec<_>>();
    let scalar_count = input.chars().count();
    if from > scalar_count {
        return None;
    }
    let offset = input.chars().take(from).map(char::len_utf16).sum();
    let (mut matched, names) = java_regex_first_match_units(
        &pattern.encode_utf16().collect::<Vec<_>>(),
        &input_units,
        require_full,
        offset,
    )?;
    let scalar_offset =
        |offset: usize| std::char::decode_utf16(input_units[..offset].iter().copied()).count();
    matched.start = scalar_offset(matched.start);
    matched.end = scalar_offset(matched.end);
    for group in matched.groups.iter_mut().flatten() {
        *group = (scalar_offset(group.0), scalar_offset(group.1));
    }
    Some((matched, names))
}

/// Reader length is the captured matching-region limit, not a fresh source
/// length query. Reads delegate to the live sequence and preserve its errors.
pub trait JavaRegexInput {
    type Error;
    fn len(&self) -> usize;
    /// Actual source length, which may differ from the captured region end.
    /// Character.codePointAt queries it only after reading a high surrogate.
    fn source_len(&self) -> Result<usize, Self::Error>;
    fn unit_at(&self, position: usize) -> Result<u16, Self::Error>;
}

impl JavaRegexInput for [u16] {
    type Error = std::convert::Infallible;
    fn len(&self) -> usize {
        <[u16]>::len(self)
    }
    fn source_len(&self) -> Result<usize, Self::Error> {
        Ok(self.len())
    }
    fn unit_at(&self, position: usize) -> Result<u16, Self::Error> {
        Ok(self[position])
    }
}

fn java_regex_read_codepoint<I: JavaRegexInput + ?Sized>(
    input: &I,
    position: usize,
) -> Result<Option<(u32, usize)>, I::Error> {
    if position >= input.len() {
        return Ok(None);
    }
    let first = input.unit_at(position)?;
    if (0xd800..=0xdbff).contains(&first) && position + 1 < input.source_len()? {
        let second = input.unit_at(position + 1)?;
        if (0xdc00..=0xdfff).contains(&second) {
            return Ok(Some((
                0x10000 + ((first as u32 - 0xd800) << 10) + second as u32 - 0xdc00,
                2,
            )));
        }
    }
    Ok(Some((first as u32, 1)))
}

fn java_regex_codepoint_at(input: &[u16], position: usize) -> Option<(u32, usize)> {
    match java_regex_read_codepoint(input, position) {
        Ok(value) => value,
        Err(impossible) => match impossible {},
    }
}

fn java_regex_first_match_units(
    pattern: &[u16],
    input: &[u16],
    require_full: bool,
    from: usize,
) -> Option<(JavaRegexMatch, std::collections::BTreeMap<String, usize>)> {
    match java_regex_first_match_reader(pattern, input, require_full, from) {
        Ok(value) => value,
        Err(impossible) => match impossible {},
    }
}

fn java_regex_first_match_reader<I: JavaRegexInput + ?Sized>(
    pattern: &[u16],
    input: &I,
    require_full: bool,
    from: usize,
) -> Result<Option<(JavaRegexMatch, std::collections::BTreeMap<String, usize>)>, I::Error> {
    let Some((alternatives, group_count, group_names)) = java_regex_parse_units(pattern) else {
        return Ok(None);
    };
    let program = java_regex_compile(&alternatives, group_count);
    Ok(
        java_regex_search_program(&program, input, require_full, from)?
            .map(|matched| (matched, group_names)),
    )
}

fn java_regex_parse(
    pattern: &str,
) -> Option<(
    Vec<Vec<JavaRegexPiece>>,
    usize,
    std::collections::BTreeMap<String, usize>,
)> {
    java_regex_parse_units(&pattern.encode_utf16().collect::<Vec<_>>())
}

fn java_regex_parse_units(
    pattern: &[u16],
) -> Option<(
    Vec<Vec<JavaRegexPiece>>,
    usize,
    std::collections::BTreeMap<String, usize>,
)> {
    let mut chars = Vec::new();
    let mut offset = 0;
    while offset < pattern.len() {
        let (value, width) = java_regex_codepoint_at(pattern, offset)?;
        chars.push(value);
        offset += width;
    }
    let mut position = 0usize;
    let mut group_count = 0usize;
    let mut group_names = std::collections::BTreeMap::new();
    let alternatives = java_regex_parse_alternatives(
        &chars,
        &mut position,
        &mut group_count,
        &mut group_names,
        false,
    )?;
    (position == chars.len()).then_some((alternatives, group_count, group_names))
}

fn java_regex_parse_alternatives(
    chars: &[u32],
    position: &mut usize,
    group_count: &mut usize,
    group_names: &mut std::collections::BTreeMap<String, usize>,
    stop_at_group_end: bool,
) -> Option<Vec<Vec<JavaRegexPiece>>> {
    let mut alternatives = Vec::new();
    loop {
        alternatives.push(java_regex_parse_sequence(
            chars,
            position,
            group_count,
            group_names,
            stop_at_group_end,
        )?);
        if chars.get(*position) != Some(&0x7c) {
            return Some(alternatives);
        }
        *position += 1;
    }
}

fn java_regex_parse_sequence(
    chars: &[u32],
    position: &mut usize,
    group_count: &mut usize,
    group_names: &mut std::collections::BTreeMap<String, usize>,
    stop_at_group_end: bool,
) -> Option<Vec<JavaRegexPiece>> {
    let mut pieces = Vec::new();
    while *position < chars.len() {
        if chars[*position] == 0x29 {
            return stop_at_group_end.then_some(pieces);
        }
        let atom = match chars[*position] {
            0x5e => {
                *position += 1;
                JavaRegexAtom::Start
            }
            0x24 => {
                *position += 1;
                JavaRegexAtom::End
            }
            0x2e => {
                *position += 1;
                JavaRegexAtom::Any
            }
            0x28 => {
                *position += 1;
                let non_capturing =
                    chars.get(*position) == Some(&0x3f) && chars.get(*position + 1) == Some(&0x3a);
                let named_capture =
                    chars.get(*position) == Some(&0x3f) && chars.get(*position + 1) == Some(&0x3c);
                if non_capturing {
                    *position += 2;
                }
                let group_index = if !non_capturing {
                    let index = *group_count;
                    *group_count += 1;
                    if named_capture {
                        *position += 2;
                        let name_start = *position;
                        while *position < chars.len() && chars[*position] != 0x3e {
                            *position += 1;
                        }
                        if *position == name_start || chars.get(*position) != Some(&0x3e) {
                            return None;
                        }
                        let name = chars[name_start..*position]
                            .iter()
                            .map(|value| char::from_u32(*value))
                            .collect::<Option<String>>()?;
                        *position += 1;
                        if group_names.insert(name, index + 1).is_some() {
                            return None;
                        }
                    } else if chars.get(*position) == Some(&0x3f) {
                        // Look-around and other Java group extensions need a
                        // dedicated semantic implementation; do not parse
                        // their punctuation as literal pattern text.
                        return None;
                    }
                    index
                } else {
                    usize::MAX
                };
                let alternatives =
                    java_regex_parse_alternatives(chars, position, group_count, group_names, true)?;
                if chars.get(*position) != Some(&0x29) {
                    return None;
                }
                *position += 1;
                JavaRegexAtom::Group {
                    index: group_index,
                    alternatives,
                }
            }
            0x5b => java_regex_parse_class(chars, position)?,
            0x5c => {
                *position += 1;
                let escaped = *chars.get(*position)?;
                *position += 1;
                match escaped {
                    0x64 => JavaRegexAtom::Digit,
                    0x44 => JavaRegexAtom::NonDigit,
                    0x73 => JavaRegexAtom::Whitespace,
                    0x53 => JavaRegexAtom::NonWhitespace,
                    0x77 => JavaRegexAtom::Word,
                    0x57 => JavaRegexAtom::NonWord,
                    0x74 => JavaRegexAtom::Literal(0x9),
                    0x6e => JavaRegexAtom::Literal(0xa),
                    0x72 => JavaRegexAtom::Literal(0xd),
                    other => {
                        JavaRegexAtom::Literal(java_regex_escaped_literal(chars, position, other)?)
                    }
                }
            }
            0x7c => return Some(pieces),
            literal => {
                *position += 1;
                JavaRegexAtom::Literal(literal)
            }
        };
        let quantified = matches!(chars.get(*position), Some(0x2a | 0x2b | 0x3f | 0x7b));
        let (min, max) = match chars.get(*position) {
            Some(0x2a) => {
                *position += 1;
                (0, None)
            }
            Some(0x2b) => {
                *position += 1;
                (1, None)
            }
            Some(0x3f) => {
                *position += 1;
                (0, Some(1))
            }
            Some(0x7b) => {
                *position += 1;
                let min = java_regex_parse_repeat_count(chars, position)?;
                let max = if chars.get(*position) == Some(&0x2c) {
                    *position += 1;
                    if chars.get(*position) == Some(&0x7d) {
                        None
                    } else {
                        Some(java_regex_parse_repeat_count(chars, position)?)
                    }
                } else {
                    Some(min)
                };
                if chars.get(*position) != Some(&0x7d) || max.is_some_and(|max| max < min) {
                    return None;
                }
                *position += 1;
                (min, max)
            }
            _ => (1, Some(1)),
        };
        pieces.push(JavaRegexPiece {
            atom,
            min,
            max,
            quantified,
        });
    }
    (!stop_at_group_end).then_some(pieces)
}

fn java_regex_parse_repeat_count(chars: &[u32], position: &mut usize) -> Option<usize> {
    let first = *position;
    let mut count = 0usize;
    while let Some(value @ 0x30..=0x39) = chars.get(*position).copied() {
        count = count
            .checked_mul(10)?
            .checked_add((value - 0x30) as usize)?;
        if count > i32::MAX as usize {
            return None;
        }
        *position += 1;
    }
    (*position != first).then_some(count)
}

fn java_regex_parse_class(chars: &[u32], position: &mut usize) -> Option<JavaRegexAtom> {
    *position += 1;
    let negated = chars.get(*position) == Some(&0x5e);
    if negated {
        *position += 1;
    }
    let mut values = Vec::new();
    while *position < chars.len() && chars[*position] != 0x5d {
        let first_in_class = values.is_empty();
        let start = java_regex_parse_class_char(chars, position)?;
        if !(first_in_class && start == 0x2d)
            && chars.get(*position) == Some(&0x2d)
            && chars.get(*position + 1) != Some(&0x5d)
        {
            *position += 1;
            let end = java_regex_parse_class_char(chars, position)?;
            values.push((start, end));
        } else {
            values.push((start, start));
        }
    }
    if chars.get(*position) != Some(&0x5d) {
        return None;
    }
    *position += 1;
    Some(JavaRegexAtom::Class {
        negated,
        ranges: values,
    })
}

fn java_regex_parse_class_char(chars: &[u32], position: &mut usize) -> Option<u32> {
    let value = *chars.get(*position)?;
    *position += 1;
    if value != 0x5c {
        return Some(value);
    }
    let escaped = *chars.get(*position)?;
    *position += 1;
    match escaped {
        0x74 => Some(0x9),
        0x6e => Some(0xa),
        0x72 => Some(0xd),
        other => java_regex_escaped_literal(chars, position, other),
    }
}

fn java_regex_end_anchor<I: JavaRegexInput + ?Sized>(
    input: &I,
    position: usize,
) -> Result<bool, I::Error> {
    let end = input.len();
    if position == end {
        return Ok(true);
    }
    if position + 2 == end
        && input.unit_at(position)? == 0x0d
        && input.unit_at(position + 1)? == 0x0a
    {
        return Ok(true);
    }
    if position + 1 != end {
        return Ok(false);
    }
    let unit = input.unit_at(position)?;
    if !matches!(unit, 0x0a | 0x0d | 0x85 | 0x2028 | 0x2029) {
        return Ok(false);
    }
    Ok(!(unit == 0x0a && position > 0 && input.unit_at(position - 1)? == 0x0d))
}

fn java_regex_parse_hex(chars: &[u32], position: &mut usize, digits: usize) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..digits {
        let digit = char::from_u32(*chars.get(*position)?)?.to_digit(16)?;
        value = value.checked_mul(16)?.checked_add(digit)?;
        *position += 1;
    }
    Some(value)
}

fn java_regex_escaped_literal(chars: &[u32], position: &mut usize, escaped: u32) -> Option<u32> {
    match escaped {
        0x75 => {
            let first = java_regex_parse_hex(chars, position, 4)?;
            // Adjacent escaped surrogate units form one pattern codepoint,
            // just like a literal pair in a Java String pattern.
            let after_first = *position;
            if (0xd800..=0xdbff).contains(&first)
                && chars.get(*position..*position + 2) == Some(&[0x5c, 0x75])
            {
                *position += 2;
                if let Some(second) = java_regex_parse_hex(chars, position, 4)
                    .filter(|unit| (0xdc00..=0xdfff).contains(unit))
                {
                    return Some(0x10000 + ((first - 0xd800) << 10) + second - 0xdc00);
                }
                *position = after_first;
            }
            Some(first)
        }
        0x78 => {
            if chars.get(*position) != Some(&0x7b) {
                return java_regex_parse_hex(chars, position, 2);
            }
            *position += 1;
            let first = *position;
            let mut value = 0u32;
            while chars.get(*position) != Some(&0x7d) {
                let digit = char::from_u32(*chars.get(*position)?)?.to_digit(16)?;
                value = value.checked_mul(16)?.checked_add(digit)?;
                *position += 1;
            }
            if *position == first || value > 0x10ffff {
                return None;
            }
            *position += 1;
            Some(value)
        }
        // Unknown alphabetic/digit escapes are not literal punctuation.
        value if char::from_u32(value).is_some_and(|ch| ch.is_ascii_alphanumeric()) => None,
        value => Some(value),
    }
}

// Explicit depth-first backtracking keeps alternatives lazy without a Rust
// stack frame per consumed character. A fallback copies only matching state;
// it never reads characters or snapshots the source sequence.
#[derive(Debug, Clone)]
enum JavaRegexInstruction {
    Consume {
        atom: JavaRegexAtom,
        codepoint: bool,
    },
    GreedyConsume {
        atom: JavaRegexAtom,
        codepoint: bool,
        min: usize,
    },
    Start,
    End,
    CaptureStart(usize),
    CaptureEnd(usize),
    Split(usize, usize),
    Jump(usize),
    RepeatStart {
        slot: usize,
        capture: Option<usize>,
    },
    RepeatCheck {
        slot: usize,
        min: usize,
        max: Option<usize>,
        body: usize,
        done: usize,
    },
    RepeatEnd {
        slot: usize,
        min: usize,
        check: usize,
        done: usize,
        zero_progress_stops: bool,
    },
    Accept,
}

#[derive(Debug, Clone)]
struct JavaRegexProgram {
    instructions: Vec<JavaRegexInstruction>,
    group_count: usize,
    repeat_slots: usize,
    search_min: usize,
    supplementary_search: bool,
    anchored: bool,
    literal_search: Option<JavaRegexLiteralSearch>,
    memo_repeat_slots: Vec<bool>,
}

#[derive(Debug, Clone)]
struct JavaRegexLiteralSearch {
    symbols: Vec<u32>,
    last_occurrence: [usize; 128],
    suffix_shift: Vec<usize>,
    supplementary: bool,
    unit_width: usize,
}

impl JavaRegexLiteralSearch {
    fn new(symbols: Vec<u32>, supplementary: bool) -> Self {
        let mut last_occurrence = [0; 128];
        let mut suffix_shift = vec![0; symbols.len()];
        for (index, symbol) in symbols.iter().enumerate() {
            last_occurrence[*symbol as usize & 127] = index + 1;
        }
        for shift in (1..=symbols.len()).rev() {
            let mut index = symbols.len() - 1;
            while index >= shift && symbols[index] == symbols[index - shift] {
                suffix_shift[index - 1] = shift;
                index -= 1;
            }
            if index < shift {
                while index > 0 {
                    index -= 1;
                    suffix_shift[index] = shift;
                }
            }
        }
        *suffix_shift.last_mut().unwrap() = 1;
        let unit_width = symbols
            .iter()
            .map(|symbol| if *symbol > 0xffff { 2 } else { 1 })
            .sum();
        Self {
            symbols,
            last_occurrence,
            suffix_shift,
            supplementary,
            unit_width,
        }
    }

    fn next<I: JavaRegexInput + ?Sized>(
        &self,
        input: &I,
        mut start: usize,
    ) -> Result<Option<(usize, usize)>, I::Error> {
        let Some(last) = input.len().checked_sub(self.unit_width) else {
            return Ok(None);
        };
        'search: while start <= last {
            let mut remaining = if self.supplementary {
                java_regex_count_chars(input, start, self.symbols.len())?
            } else {
                self.symbols.len()
            };
            for index in (0..self.symbols.len()).rev() {
                let (symbol, width) = if self.supplementary {
                    java_regex_codepoint_before(input, start + remaining)?
                } else {
                    (input.unit_at(start + index)? as u32, 1)
                };
                if symbol != self.symbols[index] {
                    let shift = (index + 1)
                        .saturating_sub(self.last_occurrence[symbol as usize & 127])
                        .max(self.suffix_shift[index]);
                    start += if self.supplementary {
                        java_regex_count_chars(input, start, shift)?
                    } else {
                        shift
                    };
                    continue 'search;
                }
                remaining -= width;
            }
            return Ok(Some((start, start + self.unit_width)));
        }
        Ok(None)
    }
}

// Pattern.countChars has a one-character fast path with observable length/read
// callbacks. The general path captures live length once before scanning.
fn java_regex_count_chars<I: JavaRegexInput + ?Sized>(
    input: &I,
    start: usize,
    count: usize,
) -> Result<usize, I::Error> {
    if count == 1
        && start < input.source_len()?
        && !(0xd800..=0xdbff).contains(&input.unit_at(start)?)
    {
        return Ok(1);
    }
    let length = input.source_len()?;
    let mut position = start;
    for _ in 0..count {
        if position >= length {
            break;
        }
        let first = input.unit_at(position)?;
        position += 1;
        if (0xd800..=0xdbff).contains(&first)
            && position < length
            && (0xdc00..=0xdfff).contains(&input.unit_at(position)?)
        {
            position += 1;
        }
    }
    Ok(position - start)
}

fn java_regex_codepoint_before<I: JavaRegexInput + ?Sized>(
    input: &I,
    position: usize,
) -> Result<(u32, usize), I::Error> {
    let last = input.unit_at(position - 1)?;
    if (0xdc00..=0xdfff).contains(&last) && position > 1 {
        let first = input.unit_at(position - 2)?;
        if (0xd800..=0xdbff).contains(&first) {
            return Ok((
                0x10000 + ((first as u32 - 0xd800) << 10) + last as u32 - 0xdc00,
                2,
            ));
        }
    }
    Ok((last as u32, 1))
}

// JDK BMP predicates consume one code unit. Dot also consumes a code point,
// but unlike explicit supplementary predicates does not select StartS.
fn java_regex_supplementary_atom(atom: &JavaRegexAtom) -> bool {
    let supplementary =
        |first: u32, last: u32| last > 0xffff || (first <= 0xdfff && last >= 0xd800);
    match atom {
        JavaRegexAtom::Literal(value) => supplementary(*value, *value),
        JavaRegexAtom::Class { negated, ranges } => {
            *negated || ranges.iter().any(|(a, b)| supplementary(*a, *b))
        }
        JavaRegexAtom::NonDigit | JavaRegexAtom::NonWhitespace | JavaRegexAtom::NonWord => true,
        JavaRegexAtom::Group { alternatives, .. } => alternatives
            .iter()
            .flatten()
            .any(|piece| java_regex_supplementary_atom(&piece.atom)),
        _ => false,
    }
}

fn java_regex_deterministic(atom: &JavaRegexAtom) -> bool {
    match atom {
        JavaRegexAtom::Group { alternatives, .. } => {
            alternatives.len() == 1
                && alternatives[0].iter().all(|piece| {
                    piece.max == Some(piece.min) && java_regex_deterministic(&piece.atom)
                })
        }
        _ => true,
    }
}

// Study node counts rather than UTF16 widths. A nondeterministic quantified
// group uses a Loop/Prolog node, whose study stops before its body and suffix.
fn java_regex_study_min(alternatives: &[Vec<JavaRegexPiece>]) -> usize {
    fn study(alternatives: &[Vec<JavaRegexPiece>]) -> (usize, bool) {
        let branches = alternatives
            .iter()
            .map(|pieces| {
                let mut min = 0usize;
                for piece in pieces {
                    let (atom_min, stops) = match &piece.atom {
                        JavaRegexAtom::Start | JavaRegexAtom::End => (0, false),
                        JavaRegexAtom::Group { alternatives, .. } => {
                            if piece.quantified
                                && !(piece.min == 0 && piece.max == Some(1))
                                && !java_regex_deterministic(&piece.atom)
                            {
                                return (min, true);
                            }
                            study(alternatives)
                        }
                        _ => (1, false),
                    };
                    min = min.saturating_add(atom_min.saturating_mul(piece.min));
                    if stops && !piece.quantified {
                        return (min, true);
                    }
                }
                (min, false)
            })
            .collect::<Vec<_>>();
        // Branch.study continues through the shared connector even when an
        // individual alternative's study ended at a Loop.
        (
            branches.iter().map(|(min, _)| *min).min().unwrap_or(0),
            branches.len() == 1 && branches[0].1,
        )
    }
    study(alternatives).0
}

fn java_regex_compile(
    alternatives: &[Vec<JavaRegexPiece>],
    group_count: usize,
) -> JavaRegexProgram {
    java_regex_compile_with_literal_search(alternatives, group_count, true)
}

fn java_regex_compile_with_literal_search(
    alternatives: &[Vec<JavaRegexPiece>],
    group_count: usize,
    allow_literal_search: bool,
) -> JavaRegexProgram {
    fn alternatives_into(alternatives: &[Vec<JavaRegexPiece>], program: &mut JavaRegexProgram) {
        let mut exits = Vec::new();
        for (index, pieces) in alternatives.iter().enumerate() {
            let split = (index + 1 < alternatives.len()).then(|| {
                let split = program.instructions.len();
                program.instructions.push(JavaRegexInstruction::Split(0, 0));
                split
            });
            let mut index = 0;
            while index < pieces.len() {
                let literal = |piece: &JavaRegexPiece| {
                    !piece.quantified
                        && piece.min == 1
                        && piece.max == Some(1)
                        && matches!(piece.atom, JavaRegexAtom::Literal(_))
                };
                if literal(&pieces[index]) {
                    let first = index;
                    while index < pieces.len() && literal(&pieces[index]) {
                        index += 1;
                    }
                    // SliceS decodes every member of a supplementary literal run.
                    let codepoint = pieces[first..index]
                        .iter()
                        .any(|piece| java_regex_supplementary_atom(&piece.atom));
                    for piece in &pieces[first..index] {
                        program.instructions.push(JavaRegexInstruction::Consume {
                            atom: piece.atom.clone(),
                            codepoint,
                        });
                    }
                } else {
                    piece_into(&pieces[index], program);
                    index += 1;
                }
            }
            if let Some(split) = split {
                exits.push(program.instructions.len());
                program.instructions.push(JavaRegexInstruction::Jump(0));
                program.instructions[split] =
                    JavaRegexInstruction::Split(split + 1, program.instructions.len());
            }
        }
        let end = program.instructions.len();
        for exit in exits {
            program.instructions[exit] = JavaRegexInstruction::Jump(end);
        }
    }
    fn atom_into(atom: &JavaRegexAtom, program: &mut JavaRegexProgram) {
        match atom {
            JavaRegexAtom::Start => program.instructions.push(JavaRegexInstruction::Start),
            JavaRegexAtom::End => program.instructions.push(JavaRegexInstruction::End),
            JavaRegexAtom::Group {
                index,
                alternatives,
            } => {
                if *index != usize::MAX {
                    program
                        .instructions
                        .push(JavaRegexInstruction::CaptureStart(*index));
                }
                alternatives_into(alternatives, program);
                if *index != usize::MAX {
                    program
                        .instructions
                        .push(JavaRegexInstruction::CaptureEnd(*index));
                }
            }
            value => program.instructions.push(JavaRegexInstruction::Consume {
                atom: value.clone(),
                codepoint: matches!(value, JavaRegexAtom::Any)
                    || java_regex_supplementary_atom(value),
            }),
        }
    }
    fn piece_into(piece: &JavaRegexPiece, program: &mut JavaRegexProgram) {
        if piece.max.is_none()
            && !matches!(
                piece.atom,
                JavaRegexAtom::Group { .. } | JavaRegexAtom::Start | JavaRegexAtom::End
            )
        {
            program
                .instructions
                .push(JavaRegexInstruction::GreedyConsume {
                    atom: piece.atom.clone(),
                    min: piece.min,
                    codepoint: matches!(piece.atom, JavaRegexAtom::Any)
                        || java_regex_supplementary_atom(&piece.atom),
                });
            return;
        }
        if !piece.quantified && piece.min == 1 && piece.max == Some(1) {
            atom_into(&piece.atom, program);
            return;
        }
        if piece.max == Some(0) {
            return;
        }
        let slot = program.repeat_slots;
        program.repeat_slots += 1;
        program.memo_repeat_slots.push(
            piece.max.is_none()
                && matches!(piece.atom, JavaRegexAtom::Group { .. })
                && !java_regex_deterministic(&piece.atom),
        );
        let capture = match &piece.atom {
            JavaRegexAtom::Group { index, .. }
                if *index != usize::MAX && java_regex_deterministic(&piece.atom) =>
            {
                Some(*index)
            }
            _ => None,
        };
        program
            .instructions
            .push(JavaRegexInstruction::RepeatStart { slot, capture });
        let check = program.instructions.len();
        program
            .instructions
            .push(JavaRegexInstruction::RepeatCheck {
                slot,
                min: piece.min,
                max: piece.max,
                body: check + 1,
                done: 0,
            });
        atom_into(&piece.atom, program);
        if matches!(piece.atom, JavaRegexAtom::Group { .. }) {
            // A quantified outer group replaces its nested top closure nodes.
            program.memo_repeat_slots[slot + 1..].fill(false);
        }
        let repeat_end = program.instructions.len();
        program.instructions.push(JavaRegexInstruction::RepeatEnd {
            slot,
            min: piece.min,
            check,
            done: 0,
            zero_progress_stops: matches!(piece.atom, JavaRegexAtom::Group { .. })
                && !java_regex_deterministic(&piece.atom),
        });
        let done = program.instructions.len();
        program.instructions[check] = JavaRegexInstruction::RepeatCheck {
            slot,
            min: piece.min,
            max: piece.max,
            body: check + 1,
            done,
        };
        program.instructions[repeat_end] = JavaRegexInstruction::RepeatEnd {
            slot,
            min: piece.min,
            check,
            done,
            zero_progress_stops: matches!(piece.atom, JavaRegexAtom::Group { .. })
                && !java_regex_deterministic(&piece.atom),
        };
    }
    let literal_search = if allow_literal_search && alternatives.len() == 1 {
        let symbols = alternatives[0]
            .iter()
            .take_while(|piece| {
                !piece.quantified
                    && piece.min == 1
                    && piece.max == Some(1)
                    && matches!(piece.atom, JavaRegexAtom::Literal(_))
            })
            .map(|piece| match piece.atom {
                JavaRegexAtom::Literal(symbol) => symbol,
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        (symbols.len() >= 4).then(|| {
            let supplementary = symbols
                .iter()
                .any(|symbol| *symbol >= 0x10000 || (0xd800..=0xdfff).contains(symbol));
            JavaRegexLiteralSearch::new(symbols, supplementary)
        })
    } else {
        None
    };
    let mut program = JavaRegexProgram {
        instructions: Vec::new(),
        group_count,
        repeat_slots: 0,
        search_min: java_regex_study_min(alternatives),
        supplementary_search: alternatives
            .iter()
            .flatten()
            .any(|piece| java_regex_supplementary_atom(&piece.atom)),
        anchored: alternatives.len() == 1
            && alternatives[0].first().is_some_and(|piece| {
                matches!(piece.atom, JavaRegexAtom::Start) && piece.min == 1 && piece.max == Some(1)
            }),
        literal_search,
        memo_repeat_slots: Vec::new(),
    };
    alternatives_into(alternatives, &mut program);
    program.instructions.push(JavaRegexInstruction::Accept);
    program
}

#[derive(Clone, Default)]
struct JavaRegexRepeatState {
    count: usize,
    previous_position: usize,
    capture: Option<usize>,
    previous_capture: Option<(usize, usize)>,
}

#[derive(Clone)]
struct JavaRegexBacktrack {
    pc: usize,
    position: usize,
    groups: Vec<Option<(usize, usize)>>,
    repeats: Vec<JavaRegexRepeatState>,
}

enum JavaRegexFallback {
    State(JavaRegexBacktrack),
    RepeatFailure {
        state: JavaRegexBacktrack,
        slot: usize,
        position: usize,
    },
    Greedy {
        state: JavaRegexBacktrack,
        first: usize,
        count: usize,
        min: usize,
        codepoint: bool,
    },
}

fn java_regex_atom_matches(atom: &JavaRegexAtom, ch: u32) -> bool {
    match atom {
        JavaRegexAtom::Literal(expected) => ch == *expected,
        JavaRegexAtom::Any => !matches!(ch, 0x0a | 0x0d | 0x85 | 0x2028 | 0x2029),
        JavaRegexAtom::Digit => (0x30..=0x39).contains(&ch),
        JavaRegexAtom::NonDigit => !(0x30..=0x39).contains(&ch),
        JavaRegexAtom::Whitespace => matches!(ch, 0x09..=0x0d | 0x20),
        JavaRegexAtom::NonWhitespace => !matches!(ch, 0x09..=0x0d | 0x20),
        JavaRegexAtom::Word => matches!(ch, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x5f),
        JavaRegexAtom::NonWord => !matches!(ch, 0x30..=0x39 | 0x41..=0x5a | 0x61..=0x7a | 0x5f),
        JavaRegexAtom::Class { negated, ranges } => {
            ranges
                .iter()
                .any(|(first, last)| *first <= ch && ch <= *last)
                != *negated
        }
        _ => unreachable!("non-consuming regex atom in consume instruction"),
    }
}

fn java_regex_search_program<I: JavaRegexInput + ?Sized>(
    program: &JavaRegexProgram,
    input: &I,
    require_full: bool,
    from: usize,
) -> Result<Option<JavaRegexMatch>, I::Error> {
    if from > input.len() || (require_full && from != 0) {
        return Ok(None);
    }
    let prefix = if require_full {
        None
    } else {
        program.literal_search.as_ref()
    };
    let last_origin = if require_full || program.anchored {
        from
    } else {
        let min = prefix.map_or(program.search_min, |prefix| prefix.unit_width);
        let Some(last) = input.len().checked_sub(min) else {
            return Ok(None);
        };
        if from > last {
            return Ok(None);
        }
        last
    };
    let mut start = from;
    let mut failed_repeat_positions = vec![std::collections::BTreeSet::new(); program.repeat_slots];
    loop {
        let (pc, position) = if let Some(prefix) = prefix {
            let Some((origin, end)) = prefix.next(input, start)? else {
                return Ok(None);
            };
            start = origin;
            (prefix.symbols.len(), end)
        } else {
            (0, start)
        };
        let mut state = JavaRegexBacktrack {
            pc,
            position,
            groups: vec![None; program.group_count],
            repeats: vec![JavaRegexRepeatState::default(); program.repeat_slots],
        };
        let mut stack = Vec::new();
        loop {
            let mut failed = false;
            match &program.instructions[state.pc] {
                JavaRegexInstruction::Consume { atom, codepoint } => {
                    let symbol = if *codepoint {
                        java_regex_read_codepoint(input, state.position)?
                    } else if state.position < input.len() {
                        Some((input.unit_at(state.position)? as u32, 1))
                    } else {
                        None
                    };
                    if let Some((ch, width)) = symbol {
                        let matched = java_regex_atom_matches(atom, ch);
                        if matched && state.position + width <= input.len() {
                            state.position += width;
                            state.pc += 1;
                        } else {
                            failed = true;
                        }
                    } else {
                        failed = true;
                    }
                }
                JavaRegexInstruction::GreedyConsume {
                    atom,
                    codepoint,
                    min,
                } => {
                    let first = state.position;
                    let mut count = 0;
                    while state.position < input.len() {
                        let (mut ch, mut width) = if *codepoint {
                            java_regex_read_codepoint(input, state.position)?.unwrap()
                        } else {
                            (input.unit_at(state.position)? as u32, 1)
                        };
                        if state.position + width > input.len() {
                            // CharPropertyGreedy re-reads the raw final unit when
                            // the live source now has a pair crossing the region.
                            ch = input.unit_at(state.position)? as u32;
                            width = 1;
                        }
                        if !java_regex_atom_matches(atom, ch) {
                            break;
                        }
                        state.position += width;
                        count += 1;
                    }
                    if count < *min {
                        failed = true;
                    } else {
                        state.pc += 1;
                        if count > *min {
                            stack.push(JavaRegexFallback::Greedy {
                                state: state.clone(),
                                first,
                                count,
                                min: *min,
                                codepoint: *codepoint,
                            });
                        }
                    }
                }
                JavaRegexInstruction::Start => {
                    if state.position == 0 {
                        state.pc += 1;
                    } else {
                        failed = true;
                    }
                }
                JavaRegexInstruction::End => {
                    if java_regex_end_anchor(input, state.position)? {
                        state.pc += 1;
                    } else {
                        failed = true;
                    }
                }
                JavaRegexInstruction::CaptureStart(group) => {
                    state.groups[*group] = Some((state.position, state.position));
                    state.pc += 1;
                }
                JavaRegexInstruction::CaptureEnd(group) => {
                    let first = state.groups[*group].unwrap().0;
                    state.groups[*group] = Some((first, state.position));
                    state.pc += 1;
                }
                JavaRegexInstruction::Split(first, second) => {
                    let mut fallback = state.clone();
                    fallback.pc = *second;
                    stack.push(JavaRegexFallback::State(fallback));
                    state.pc = *first;
                }
                JavaRegexInstruction::Jump(target) => {
                    state.pc = *target;
                }
                JavaRegexInstruction::RepeatStart { slot, capture } => {
                    state.repeats[*slot] = JavaRegexRepeatState {
                        count: 0,
                        previous_position: state.position,
                        capture: *capture,
                        previous_capture: capture.and_then(|group| state.groups[group]),
                    };
                    state.pc += 1;
                }
                JavaRegexInstruction::RepeatCheck {
                    slot,
                    min,
                    max,
                    body,
                    done,
                } => {
                    let count = state.repeats[*slot].count;
                    let memo = count > 0 && count >= *min && program.memo_repeat_slots[*slot];
                    if max.map_or(false, |max| count >= max)
                        || (memo && failed_repeat_positions[*slot].contains(&state.position))
                    {
                        state.pc = *done;
                    } else {
                        if count >= *min {
                            let mut fallback = state.clone();
                            fallback.pc = *done;
                            if memo {
                                stack.push(JavaRegexFallback::RepeatFailure {
                                    state: fallback,
                                    slot: *slot,
                                    position: state.position,
                                });
                            } else {
                                stack.push(JavaRegexFallback::State(fallback));
                            }
                        }
                        state.repeats[*slot].previous_position = state.position;
                        state.repeats[*slot].previous_capture = state.repeats[*slot]
                            .capture
                            .and_then(|group| state.groups[group]);
                        state.pc = *body;
                    }
                }
                JavaRegexInstruction::RepeatEnd {
                    slot,
                    min,
                    check,
                    done,
                    zero_progress_stops,
                } => {
                    let repetition = &mut state.repeats[*slot];
                    let count = repetition.count;
                    let previous = repetition.previous_position;
                    repetition.count += 1;
                    // A deterministic quantified outer group keeps its prior
                    // capture on an optional zero-progress iteration. Nested
                    // groups and mandatory iterations retain their captures.
                    if previous == state.position && count >= *min {
                        if let Some(group) = repetition.capture {
                            state.groups[group] = repetition.previous_capture;
                        }
                    }
                    state.pc = if previous == state.position
                        && (*zero_progress_stops || count + 1 >= *min)
                    {
                        *done
                    } else {
                        *check
                    };
                }
                JavaRegexInstruction::Accept => {
                    if !require_full || state.position == input.len() {
                        return Ok(Some(JavaRegexMatch {
                            start,
                            end: state.position,
                            groups: state.groups,
                        }));
                    }
                    failed = true;
                }
            }
            if failed {
                match stack.pop() {
                    Some(JavaRegexFallback::State(fallback)) => state = fallback,
                    Some(JavaRegexFallback::RepeatFailure {
                        state: fallback,
                        slot,
                        position,
                    }) => {
                        failed_repeat_positions[slot].insert(position);
                        state = fallback;
                    }
                    Some(JavaRegexFallback::Greedy {
                        state: mut fallback,
                        first,
                        count,
                        min,
                        codepoint,
                    }) => {
                        let width = if codepoint {
                            java_regex_codepoint_before(input, fallback.position)?.1
                        } else {
                            1
                        };
                        fallback.position = first.max(fallback.position - width);
                        if count - 1 > min {
                            stack.push(JavaRegexFallback::Greedy {
                                state: fallback.clone(),
                                first,
                                count: count - 1,
                                min,
                                codepoint,
                            });
                        }
                        state = fallback;
                    }
                    None => break,
                }
            }
        }
        if start >= last_origin {
            return Ok(None);
        }
        start += if let Some(prefix) = prefix {
            if prefix.supplementary {
                java_regex_count_chars(input, start, 1)?
            } else {
                1
            }
        } else if program.supplementary_search {
            // StartS re-reads only before another search origin remains.
            java_regex_read_codepoint(input, start)?
                .expect("in-region regex origin")
                .1
        } else {
            1
        };
        if start > last_origin {
            return Ok(None);
        }
    }
}

fn java_regex_match_strings(
    input: &str,
    matched: &JavaRegexMatch,
) -> (String, Vec<Option<String>>) {
    let chars = input.chars().collect::<Vec<_>>();
    let matched_text = chars[matched.start..matched.end].iter().collect();
    let groups = matched
        .groups
        .iter()
        .map(|span| span.map(|(start, end)| chars[start..end].iter().collect()))
        .collect();
    (matched_text, groups)
}

fn java_regex_replace_all(pattern: &str, input: &str, replacement: &str) -> String {
    let chars = input.chars().collect::<Vec<_>>();
    let mut output = String::new();
    let mut emitted = 0usize;
    let mut search = 0usize;
    while let Some((matched, _)) = java_regex_first_match_from(pattern, input, false, search) {
        output.extend(chars[emitted..matched.start].iter());
        output.push_str(&java_regex_expand_replacement(replacement, input, &matched));
        emitted = matched.end;
        search = matched.end;
        if matched.end == matched.start {
            if search == chars.len() {
                break;
            }
            search += 1;
        }
    }
    output.extend(chars[emitted..].iter());
    output
}

fn java_regex_replace_first(pattern: &str, input: &str, replacement: &str) -> Option<String> {
    let (matched, _) = java_regex_first_match(pattern, input, false)?;
    let chars = input.chars().collect::<Vec<_>>();
    let mut output = String::new();
    output.extend(chars[..matched.start].iter());
    output.push_str(&java_regex_expand_replacement(replacement, input, &matched));
    output.extend(chars[matched.end..].iter());
    Some(output)
}

fn java_regex_expand_replacement(
    replacement: &str,
    input: &str,
    matched: &JavaRegexMatch,
) -> String {
    let chars = input.chars().collect::<Vec<_>>();
    let mut output = String::new();
    let replacement_chars = replacement.chars().collect::<Vec<_>>();
    let mut index = 0usize;
    while index < replacement_chars.len() {
        if replacement_chars[index] == '$'
            && replacement_chars
                .get(index + 1)
                .is_some_and(|ch| ch.is_ascii_digit())
        {
            index += 1;
            let mut group = 0usize;
            while index < replacement_chars.len() && replacement_chars[index].is_ascii_digit() {
                group = group * 10 + replacement_chars[index].to_digit(10).unwrap_or(0) as usize;
                index += 1;
            }
            let span = if group == 0 {
                Some((matched.start, matched.end))
            } else {
                matched.groups.get(group - 1).copied().flatten()
            };
            if let Some((start, end)) = span {
                output.extend(chars[start..end].iter());
            }
            continue;
        }
        if replacement_chars[index] == '\\' && index + 1 < replacement_chars.len() {
            index += 1;
        }
        output.push(replacement_chars[index]);
        index += 1;
    }
    output
}

fn java_regex_char_to_byte_index(value: &str, char_index: usize) -> usize {
    value
        .char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(value.len())
}
