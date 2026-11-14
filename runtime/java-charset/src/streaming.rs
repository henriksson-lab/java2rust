//! Incremental replacement encoder. Snapshot codecs remain separate: a write
//! boundary neither finishes input nor resets a stateful charset or its BOM.
use crate::{Charset, CodecError, unicode};

#[derive(Debug)]
enum State {
    Stateless,
    DoubleByte { pending: Option<u16> },
    Unicode { started: bool },
    Japanese { mode: usize },
    Ebcdic { double: bool },
    ChineseKorean { shift: bool, flags: u8 },
}

/// One encoder owns its profile state and at most one unfinished UTF-16 unit
/// (a high surrogate or a JIS combining-prefix unit).
/// Returned bytes have no transport buffering; byte-buffer capacity and sink
/// errors belong to the writer. This API does not model output overflow.
#[derive(Debug)]
pub struct Encoder {
    charset: Charset,
    state: State,
    pending_high: Option<u16>,
    closed: bool,
}

impl Encoder {
    pub fn new(charset: Charset) -> Result<Self, CodecError> {
        charset.encoder_replacement()?;
        if !charset.has_snapshot_codec() {
            return Err(CodecError::ProfileUnavailable(charset.name()));
        }
        let state = if charset.has_unicode_profile() {
            State::Unicode { started: false }
        } else if charset.has_double_byte_profile() {
            State::DoubleByte { pending: None }
        } else if charset.has_iso2022jp_profile() {
            State::Japanese { mode: 0 }
        } else if charset.has_ebcdic_profile() {
            State::Ebcdic { double: false }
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
            pending_high: None,
            closed: false,
        })
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn encode(&mut self, units: &[u16]) -> Vec<u8> {
        assert!(!self.closed, "encoding after end of input");
        if units.is_empty() {
            return Vec::new();
        }
        if let State::DoubleByte { pending } = &mut self.state {
            let entry = self.charset.entry();
            return entry.double_byte.as_ref().unwrap().encode_chunk(
                units,
                &entry.encoder_replacement,
                pending,
                false,
            );
        }
        let mut input = Vec::with_capacity(units.len() + 1);
        input.extend(self.pending_high.take());
        input.extend_from_slice(units);
        if input
            .last()
            .is_some_and(|unit| (0xd800..=0xdbff).contains(unit))
        {
            self.pending_high = input.pop();
        }
        self.encode_complete(&input, true)
    }

    fn encode_complete(&mut self, units: &[u16], has_input: bool) -> Vec<u8> {
        let entry = self.charset.entry();
        match &mut self.state {
            State::Stateless => self
                .charset
                .encode(units)
                .expect("validated stateless profile"),
            State::DoubleByte { .. } => unreachable!("double-byte encoder owns its pending input"),
            State::Japanese { mode } => entry.iso2022jp.as_ref().unwrap().encode_chunk(units, mode),
            State::Ebcdic { double } => entry.ebcdic.as_ref().unwrap().encode_chunk(
                units,
                &entry.encoder_replacement,
                double,
            ),
            State::ChineseKorean { shift, flags } => entry
                .iso2022cnkr
                .as_ref()
                .unwrap()
                .encode_chunk(units, &entry.encoder_replacement, shift, flags),
            State::Unicode { started } => {
                let profile = unicode::profile(entry.name).unwrap();
                let mut prefix = Vec::new();
                let unmarked = match profile {
                    unicode::Profile::Utf16 {
                        little,
                        mark,
                        detect,
                    } => {
                        if has_input && !*started && mark {
                            prefix.extend_from_slice(if little {
                                &[0xff, 0xfe]
                            } else {
                                &[0xfe, 0xff]
                            });
                        }
                        unicode::Profile::Utf16 {
                            little,
                            mark: false,
                            detect,
                        }
                    }
                    unicode::Profile::Utf32 {
                        little,
                        mark,
                        detect,
                    } => {
                        if has_input && !*started && mark {
                            prefix.extend_from_slice(if little {
                                &[0xff, 0xfe, 0, 0]
                            } else {
                                &[0, 0, 0xfe, 0xff]
                            });
                        }
                        unicode::Profile::Utf32 {
                            little,
                            mark: false,
                            detect,
                        }
                    }
                    other => other,
                };
                *started |= has_input;
                prefix.extend(unmarked.encode(units));
                prefix
            }
        }
    }

    /// End input once, replacing an unmatched high surrogate before flushing
    /// the profile's terminal bytes. Repeated close has no further output.
    pub fn finish(&mut self) -> Vec<u8> {
        if self.closed {
            return Vec::new();
        }
        if let State::DoubleByte { pending } = &mut self.state {
            let entry = self.charset.entry();
            let bytes = entry.double_byte.as_ref().unwrap().encode_chunk(
                &[],
                &entry.encoder_replacement,
                pending,
                true,
            );
            self.closed = true;
            return bytes;
        }
        let mut bytes = if let Some(high) = self.pending_high.take() {
            self.encode_complete(&[high], true)
        } else {
            Vec::new()
        };
        match &mut self.state {
            State::Japanese { mode } => crate::iso2022jp::Table::finish_encoding(mode, &mut bytes),
            State::Ebcdic { double } => crate::ebcdic::Table::finish_encoding(double, &mut bytes),
            _ => {}
        }
        self.closed = true;
        bytes
    }
}
