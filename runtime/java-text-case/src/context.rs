use crate::{
    Direction, data,
    word::{Cursor, point_at},
};
use std::borrow::Cow;

fn point_before(input: &[u16], end: usize) -> (u32, usize) {
    let last = input[end - 1];
    if (0xdc00..=0xdfff).contains(&last) && end > 1 && (0xd800..=0xdbff).contains(&input[end - 2]) {
        (point_at(input, end - 2).0, 2)
    } else {
        (last as u32, 1)
    }
}

fn final_cased(input: &[u16], offset: usize, language: &str) -> bool {
    let tables = data::tables();
    let profile = tables
        .word_for_exact_tag(if language == "th" { "th" } else { "und" })
        .unwrap();
    // The JVM creates a fresh iterator for each conditional sigma, then reuses
    // that iterator while searching backward and forward within the word.
    let mut words = Cursor::new(input, profile);
    let mut before = offset;
    while !words.is_boundary(before).unwrap() {
        let (point, width) = point_before(input, before);
        if tables.flags(point) & 256 != 0 {
            let mut after = offset + point_at(input, offset).1;
            while after < input.len() && !words.is_boundary(after).unwrap() {
                let (point, width) = point_at(input, after);
                if tables.flags(point) & 256 != 0 {
                    return false;
                }
                after += width;
            }
            return true;
        }
        before -= width;
    }
    false
}

fn condition(input: &[u16], offset: usize, language: &str, kind: i32) -> bool {
    if kind == 0 {
        return true;
    }
    if kind == 1 {
        return final_cased(input, offset, language);
    }
    let tables = data::tables();
    if kind == 2 || kind == 4 {
        let mut cursor = offset;
        while cursor > 0 {
            let (point, width) = point_before(input, cursor);
            let flags = tables.flags(point);
            if (kind == 2 && flags & 512 != 0) || (kind == 4 && point == 0x49) {
                return true;
            }
            if flags & 255 == 0 || flags & 255 == 230 {
                return false;
            }
            cursor -= width;
        }
        return false;
    }
    assert!(kind == 3 || kind == 5, "unknown pinned casing condition");
    let mut cursor = offset + point_at(input, offset).1;
    while cursor < input.len() {
        let (point, width) = point_at(input, cursor);
        if kind == 5 && point == 0x307 {
            return false;
        }
        let combining = tables.flags(point) & 255;
        if kind == 3 && combining == 230 {
            return true;
        }
        if combining == 0 || combining == 230 {
            break;
        }
        cursor += width;
    }
    kind == 5
}

pub(crate) fn convert<'a>(
    input: &'a [u16],
    direction: Direction,
    language: &str,
) -> Cow<'a, [u16]> {
    let tables = data::tables();
    let allocation_bit = match direction {
        Direction::Lower => 1024,
        Direction::Upper => 2048,
    };
    // The first-conversion scan is over code units, not scalar values. Even an
    // unchanged supplementary character or lone surrogate enters the copying
    // path. Conditional rules before this position must not modify the prefix.
    let Some(start) = input
        .iter()
        .position(|unit| tables.flags(*unit as u32) & allocation_bit != 0)
    else {
        return Cow::Borrowed(input);
    };
    let mut output = input[..start].to_vec();
    let mut offset = start;
    while offset < input.len() {
        let (point, width) = point_at(input, offset);
        let mut selected = None;
        for entry in &tables.conditional {
            if entry.point != point || (!entry.language.is_empty() && entry.language != language) {
                continue;
            }
            if condition(input, offset, language, entry.condition) {
                selected = Some(match direction {
                    Direction::Lower => entry.lower,
                    Direction::Upper => entry.upper,
                });
                if !entry.language.is_empty() {
                    break;
                }
            }
        }
        if let Some(mapping) = selected {
            output.extend(mapping.to_vec());
        } else if let Ok(index) = tables
            .mappings
            .binary_search_by_key(&point, |mapping| mapping.point)
        {
            let mapping = &tables.mappings[index];
            output.extend(
                match direction {
                    Direction::Lower => mapping.lower,
                    Direction::Upper => mapping.upper,
                }
                .to_vec(),
            );
        } else {
            output.extend_from_slice(&input[offset..offset + width]);
        }
        offset += width;
    }
    Cow::Owned(output)
}
