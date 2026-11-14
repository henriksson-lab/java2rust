//! Raw bounded REPLACE encoding. Input/output cursors follow the encoder,
//! rather than a Writer's separately owned leftover-character convention.
use crate::{Charset, CodecError, unicode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeStatus {
    Underflow,
    Overflow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncodeStep {
    pub consumed: usize,
    pub produced: usize,
    pub status: EncodeStatus,
}
#[derive(Clone, Debug)]
enum State {
    Stateless,
    DoubleByte(Option<u16>),
    Unicode(bool),
    Japanese(usize),
    Ebcdic(bool),
    ChineseKorean { shift: bool, flags: u8 },
}

/// A session with the registered encoder's default replacement bytes/actions.
/// A nonfinal trailing high surrogate remains in the caller's unconsumed input.
/// Only a JIS combining BMP prefix is consumed into an internal pending unit.
/// This does not implement Writer buffering, arbitrary CharsetEncoder actions,
/// Java monitor behavior, or sink IO/error recovery.
#[derive(Debug)]
pub struct ReplacementEncoder {
    charset: Charset,
    state: State,
    end_seen: bool,
    end_complete: bool,
    finished: bool,
}
impl ReplacementEncoder {
    pub fn new(charset: Charset) -> Result<Self, CodecError> {
        charset.encoder_replacement()?;
        if !charset.has_snapshot_codec() {
            return Err(CodecError::ProfileUnavailable(charset.name()));
        }
        let state = if charset.has_unicode_profile() {
            State::Unicode(false)
        } else if charset.has_double_byte_profile() {
            State::DoubleByte(None)
        } else if charset.has_iso2022jp_profile() {
            State::Japanese(0)
        } else if charset.has_ebcdic_profile() {
            State::Ebcdic(false)
        } else if charset.has_iso2022cnkr_profile() {
            State::ChineseKorean {
                shift: false,
                flags: 0,
            }
        } else {
            State::Stateless
        };
        Ok(Self {
            charset,
            state,
            end_seen: false,
            end_complete: false,
            finished: false,
        })
    }
    fn step(consumed: usize, produced: usize, status: EncodeStatus) -> EncodeStep {
        EncodeStep {
            consumed,
            produced,
            status,
        }
    }
    fn put(output: &mut [u8], produced: &mut usize, bytes: &[u8]) -> bool {
        if bytes.len() > output.len() - *produced {
            return false;
        }
        output[*produced..*produced + bytes.len()].copy_from_slice(bytes);
        *produced += bytes.len();
        true
    }
    fn scalar_width(input: &[u16], end: bool) -> Option<usize> {
        let first = *input.first()?;
        if (0xd800..=0xdbff).contains(&first) {
            if input.len() == 1 && !end {
                return None;
            }
            if input
                .get(1)
                .is_some_and(|unit| (0xdc00..=0xdfff).contains(unit))
            {
                return Some(2);
            }
        }
        Some(1)
    }
    /// Retry an overflow with exactly the unconsumed suffix. Once `end` is
    /// requested, subsequent encode retries must also pass `end=true`.
    /// Underflow after final input permits `finish_into`.
    pub fn encode_into(&mut self, input: &[u16], output: &mut [u8], end: bool) -> EncodeStep {
        assert!(!self.finished, "encoding after final flush");
        assert!(!self.end_seen || end, "nonfinal input after end requested");
        self.end_seen |= end;
        self.end_complete = false;
        if matches!(
            unicode::profile(self.charset.name()),
            Some(unicode::Profile::Utf8)
        ) {
            let step = crate::text::java_utf8_encode_into(input, output, end);
            let status = match step.status {
                crate::text::JavaUtf8EncodeStatus::Underflow => EncodeStatus::Underflow,
                crate::text::JavaUtf8EncodeStatus::Overflow => EncodeStatus::Overflow,
            };
            self.end_complete = end && status == EncodeStatus::Underflow;
            return Self::step(step.consumed, step.produced, status);
        }
        let mut consumed = 0;
        let mut produced = 0;
        // A preamble is committed independently from the first character. An
        // untouched/empty session emits no BOM, including at end of input.
        if !input.is_empty()
            && let State::Unicode(false) = self.state
        {
            let mark: &[u8] = match unicode::profile(self.charset.name()).unwrap() {
                unicode::Profile::Utf16 {
                    little, mark: true, ..
                } => {
                    if little {
                        &[255, 254]
                    } else {
                        &[254, 255]
                    }
                }
                unicode::Profile::Utf32 {
                    little, mark: true, ..
                } => {
                    if little {
                        &[255, 254, 0, 0]
                    } else {
                        &[0, 0, 254, 255]
                    }
                }
                _ => &[],
            };
            if !Self::put(output, &mut produced, mark) {
                return Self::step(0, produced, EncodeStatus::Overflow);
            }
            self.state = State::Unicode(true);
        }
        while consumed < input.len() {
            let remaining = &input[consumed..];
            let entry = self.charset.entry();
            if let State::DoubleByte(pending) = self.state.clone() {
                let table = entry.double_byte.as_ref().unwrap();
                if let Some(base) = pending {
                    if let Some(bytes) = table.combination_bytes(base, remaining[0]) {
                        if !Self::put(output, &mut produced, &bytes) {
                            return Self::step(consumed, produced, EncodeStatus::Overflow);
                        }
                        self.state = State::DoubleByte(None);
                        consumed += 1;
                    } else {
                        let bytes = self
                            .charset
                            .encode(&[base])
                            .expect("validated double-byte profile");
                        if !Self::put(output, &mut produced, &bytes) {
                            return Self::step(consumed, produced, EncodeStatus::Overflow);
                        }
                        self.state = State::DoubleByte(None);
                    }
                    continue;
                }
                if table.combination_prefix(remaining[0]) {
                    self.state = State::DoubleByte(Some(remaining[0]));
                    consumed += 1;
                    continue;
                }
            }
            // The registered single-byte kernels (including Latin1's
            // optimized kernel) check exhausted output before inspecting a
            // trailing high. The distinct native US-ASCII kernel parses the
            // high first. This is pinned native codec identity, never a Java
            // source spelling fallback; all 171 JDK profiles were observed.
            if self.charset.has_single_byte_profile()
                && self.charset.name() != "US-ASCII"
                && produced == output.len()
            {
                return Self::step(consumed, produced, EncodeStatus::Overflow);
            }
            let Some(width) = Self::scalar_width(remaining, end) else {
                return Self::step(consumed, produced, EncodeStatus::Underflow);
            };
            let scalar = &remaining[..width];
            match self.state.clone() {
                State::Japanese(mode) => {
                    let (bytes, prefix, next_mode) = entry
                        .iso2022jp
                        .as_ref()
                        .unwrap()
                        .encoding_atom(scalar, mode);
                    if prefix > 0 {
                        if !Self::put(output, &mut produced, &bytes[..prefix]) {
                            return Self::step(consumed, produced, EncodeStatus::Overflow);
                        }
                        self.state = State::Japanese(next_mode);
                        // Input is not owned until its payload is committed.
                        // Re-evaluate it in the new mode, including after a
                        // caller changes the unconsumed input on overflow.
                        continue;
                    }
                    if !Self::put(output, &mut produced, &bytes) {
                        return Self::step(consumed, produced, EncodeStatus::Overflow);
                    }
                }
                State::Ebcdic(double) => {
                    let mut next = double;
                    let bytes = entry.ebcdic.as_ref().unwrap().encode_chunk(
                        scalar,
                        &entry.encoder_replacement,
                        &mut next,
                    );
                    if next != double {
                        if !Self::put(output, &mut produced, &bytes[..1]) {
                            return Self::step(consumed, produced, EncodeStatus::Overflow);
                        }
                        self.state = State::Ebcdic(next);
                        continue;
                    }
                    if !Self::put(output, &mut produced, &bytes) {
                        return Self::step(consumed, produced, EncodeStatus::Overflow);
                    }
                }
                State::ChineseKorean { shift, flags } => {
                    let (mut next_shift, mut next_flags) = (shift, flags);
                    let bytes = entry.iso2022cnkr.as_ref().unwrap().encode_chunk(
                        scalar,
                        &entry.encoder_replacement,
                        &mut next_shift,
                        &mut next_flags,
                    );
                    // Unlike JP/EBCDIC, these JDK encoders commit the entire
                    // designation+shift+payload atomically for one character.
                    if !Self::put(output, &mut produced, &bytes) {
                        return Self::step(consumed, produced, EncodeStatus::Overflow);
                    }
                    self.state = State::ChineseKorean {
                        shift: next_shift,
                        flags: next_flags,
                    };
                }
                State::Unicode(_) => {
                    let profile = match unicode::profile(self.charset.name()).unwrap() {
                        unicode::Profile::Utf16 { little, detect, .. } => unicode::Profile::Utf16 {
                            little,
                            mark: false,
                            detect,
                        },
                        unicode::Profile::Utf32 { little, detect, .. } => unicode::Profile::Utf32 {
                            little,
                            mark: false,
                            detect,
                        },
                        other => other,
                    };
                    let bytes = profile.encode(scalar);
                    if !Self::put(output, &mut produced, &bytes) {
                        return Self::step(consumed, produced, EncodeStatus::Overflow);
                    }
                }
                State::Stateless | State::DoubleByte(None) => {
                    let bytes = self
                        .charset
                        .encode(scalar)
                        .expect("validated complete-scalar profile");
                    if !Self::put(output, &mut produced, &bytes) {
                        return Self::step(consumed, produced, EncodeStatus::Overflow);
                    }
                }
                State::DoubleByte(Some(_)) => unreachable!("pending unit handled before scalar"),
            }
            consumed += width;
        }
        self.end_complete = end;
        Self::step(consumed, produced, EncodeStatus::Underflow)
    }
    /// Flush terminal encoder bytes after final input underflow. Overflow is
    /// retryable and never loses a pending JIS prefix or terminal shift bytes.
    /// Repeated completed flushes return empty Underflow.
    pub fn finish_into(&mut self, output: &mut [u8]) -> EncodeStep {
        if self.finished {
            return Self::step(0, 0, EncodeStatus::Underflow);
        }
        assert!(self.end_complete, "flush before final input underflow");
        let bytes = match self.state.clone() {
            State::DoubleByte(Some(base)) => {
                self.charset.encode(&[base]).expect("validated JIS prefix")
            }
            State::Japanese(mut mode) => {
                let mut bytes = Vec::new();
                crate::iso2022jp::Table::finish_encoding(&mut mode, &mut bytes);
                bytes
            }
            State::Ebcdic(mut double) => {
                let mut bytes = Vec::new();
                crate::ebcdic::Table::finish_encoding(&mut double, &mut bytes);
                bytes
            }
            _ => Vec::new(),
        };
        let mut produced = 0;
        if !Self::put(output, &mut produced, &bytes) {
            return Self::step(0, 0, EncodeStatus::Overflow);
        }
        self.finished = true;
        Self::step(0, produced, EncodeStatus::Underflow)
    }
}
