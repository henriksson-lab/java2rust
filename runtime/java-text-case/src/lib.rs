//! Pinned JDK case-data primitives and word-rule kernel.
//! Translator integration and the retained Locale facade are unfinished.
#![allow(dead_code)]
mod context;
mod data;
pub mod locale;
pub mod locale_defaults;
mod word;

#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Lower,
    Upper,
}

/// Convert exact Java UTF-16 units using a normalized `Locale.getLanguage()`
/// value. A borrowed result means Java returns the original String reference;
/// an owned result requires a fresh String even when its units are unchanged.
/// Locale normalization/default state and null checks belong to the caller.
pub fn convert<'a>(
    input: &'a [u16],
    direction: Direction,
    language: &str,
) -> std::borrow::Cow<'a, [u16]> {
    context::convert(input, direction, language)
}

/// The ROOT result for a one-code-point Java String, including an unpaired
/// surrogate. This deliberately makes no contextual multi-character claim.
pub fn root_single_code_point_mapping(point: u32, direction: Direction) -> Option<Vec<u16>> {
    if point > 0x10ffff {
        return None;
    }
    let tables = data::tables();
    if let Ok(index) = tables.mappings.binary_search_by_key(&point, |p| p.point) {
        let mapping = &tables.mappings[index];
        return Some(
            match direction {
                Direction::Lower => mapping.lower,
                Direction::Upper => mapping.upper,
            }
            .to_vec(),
        );
    }
    Some(if point <= 0xffff {
        vec![point as u16]
    } else {
        let point = point - 0x10000;
        vec![
            0xd800 + (point >> 10) as u16,
            0xdc00 + (point & 1023) as u16,
        ]
    })
}

/// Reference behavior for the same one-code-point ROOT operation. Content
/// equality is not an allocation proof for the JVM's UTF-16 conversion paths.
pub fn root_single_code_point_preserves_reference(
    point: u32,
    direction: Direction,
) -> Option<bool> {
    if point > 0x10ffff {
        return None;
    }
    let bit = match direction {
        Direction::Lower => 1024,
        Direction::Upper => 2048,
    };
    Some(data::tables().flags(point) & bit == 0)
}

/// ROOT's complete forward word-rule boundaries. Locale-specific dictionary
/// segmentation is a separate prerequisite before contextual casing is wired.
pub fn root_word_boundaries(input: &[u16]) -> Vec<usize> {
    let profile = data::tables()
        .word_for_exact_tag("und")
        .expect("missing ROOT word rules");
    assert!(profile.dictionary.is_none());
    let mut boundaries = vec![0];
    let mut offset = 0;
    while let Some((next, _)) = profile.raw_next(input, offset) {
        boundaries.push(next);
        offset = next;
    }
    boundaries
}

/// Stateful ROOT boundary queries used by contextual conversion. These must
/// not be replaced by membership in the forward boundary list: the pinned
/// JVM's resynchronization is observable with arbitrary UTF-16 input.
pub struct RootWordCursor<'a>(word::Cursor<'a>);
impl<'a> RootWordCursor<'a> {
    pub fn new(input: &'a [u16]) -> Self {
        let profile = data::tables().word_for_exact_tag("und").unwrap();
        Self(word::Cursor::new(input, profile))
    }
    pub fn is_boundary(&mut self, offset: usize) -> Option<bool> {
        self.0.is_boundary(offset)
    }
}

/// Word cursor for an exact locale tag present in the pinned inventory.
/// Locale fallback/normalization belongs to the retained Locale facade.
pub struct PinnedWordCursor<'a>(word::Cursor<'a>);
impl<'a> PinnedWordCursor<'a> {
    pub fn new(input: &'a [u16], tag: &str) -> Option<Self> {
        Some(Self(word::Cursor::new(
            input,
            data::tables().word_for_exact_tag(tag)?,
        )))
    }
    pub fn next_boundary(&mut self) -> Option<usize> {
        self.0.next()
    }
    pub fn is_boundary(&mut self, offset: usize) -> Option<bool> {
        self.0.is_boundary(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_data_is_complete_and_distinguishes_context_from_scalar_mapping() {
        let data = data::tables();
        assert_eq!(
            (
                data.mappings.len(),
                data.conditional.len(),
                data.words.len(),
                data.locales.len()
            ),
            (2927, 17, 2, 165)
        );
        assert_eq!(
            root_single_code_point_mapping(0xdf, Direction::Upper),
            Some(vec![0x53, 0x53])
        );
        assert_eq!(
            root_single_code_point_mapping(0x130, Direction::Lower),
            Some(vec![0x69, 0x307])
        );
        assert_eq!(
            root_single_code_point_mapping(0x3a3, Direction::Lower),
            Some(vec![0x3c3])
        );
        assert_eq!(
            root_single_code_point_mapping(0xd800, Direction::Upper),
            Some(vec![0xd800])
        );
        assert_eq!(
            root_single_code_point_mapping(0x110000, Direction::Upper),
            None
        );
        assert_eq!(
            root_single_code_point_preserves_reference(0x61, Direction::Lower),
            Some(true)
        );
        assert_eq!(
            root_single_code_point_preserves_reference(0x1f600, Direction::Lower),
            Some(false)
        );
        assert_eq!(
            root_single_code_point_preserves_reference(0xd800, Direction::Upper),
            Some(false)
        );
        assert_eq!(
            root_single_code_point_preserves_reference(0x130, Direction::Upper),
            Some(false)
        );
        assert!(
            data.conditional
                .iter()
                .any(|c| c.point == 0x3a3 && c.condition == 1 && c.lower.to_vec() == [0x3c2])
        );
        assert_ne!(data.flags(0x2b0) & 256, 0);
        assert_ne!(data.flags(0x69) & 512, 0);
        assert_eq!(data.flags(0x307) & 255, 230);
        assert!(data.word_for_exact_tag("th").unwrap().dictionary.is_some());
    }

    #[test]
    fn contextual_conversion_preserves_java_allocation_and_prefix_rules() {
        use std::borrow::Cow;
        let text = |value: &str| value.encode_utf16().collect::<Vec<_>>();
        assert!(matches!(
            convert(&text("abc"), Direction::Lower, "tr"),
            Cow::Borrowed(_)
        ));
        assert!(matches!(
            convert(&text("😀"), Direction::Lower, ""),
            Cow::Owned(_)
        ));
        assert!(matches!(
            convert(&[0xd800], Direction::Upper, ""),
            Cow::Owned(_)
        ));
        assert!(matches!(
            convert(&text("İ"), Direction::Upper, ""),
            Cow::Owned(_)
        ));
        for (input, direction, language, expected) in [
            ("AภาษาไทยΣ", Direction::Lower, "", "aภาษาไทยς"),
            ("AภาษาไทยΣ", Direction::Lower, "th", "aภาษาไทยσ"),
            ("I\u{323}\u{307}", Direction::Lower, "tr", "i\u{323}"),
            ("I\u{301}", Direction::Lower, "lt", "i\u{307}\u{301}"),
            // Modifier i does not trigger conversion: preserve the prefix dot
            // even though a later letter forces the copying path.
            ("ᵢ\u{307}a", Direction::Upper, "lt", "ᵢ\u{307}A"),
            ("i\u{307}a", Direction::Upper, "lt", "IA"),
        ] {
            assert_eq!(&*convert(&text(input), direction, language), text(expected));
        }
    }
}
