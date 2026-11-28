//! The hosts-file Scanner's UTF8/line read boundary. This is not a general Java
//! Scanner facade. Its File/UTF8 Reader reports malformed input; characters from
//! a throwing read are not committed to the Scanner's CharBuffer. Existing
//! buffered characters still form a final line after that IOException.
pub(super) fn lines(bytes: &[u8]) -> Vec<Vec<u16>> {
    let (prefix, malformed) = match std::str::from_utf8(bytes) {
        Ok(text) => (text, false),
        Err(error) => (
            std::str::from_utf8(&bytes[..error.valid_up_to()]).expect("validated prefix"),
            true,
        ),
    };
    let units: Vec<u16> = prefix.encode_utf16().collect();
    let mut input = 0;
    let mut buffer = Vec::new();
    let mut capacity = 1024;
    let mut position = 0;
    let mut closed = false;
    let mut lines = Vec::new();
    loop {
        let separator = buffer[position..]
            .iter()
            .position(|&u| matches!(u, 0x0a | 0x0d | 0x85 | 0x2028 | 0x2029))
            .map(|i| i + position);
        if let Some(at) = separator {
            // A CR at a live buffer's end needs more input to distinguish CRLF.
            if buffer[at] != 0x0d || at + 1 < buffer.len() || closed {
                lines.push(buffer[position..at].to_vec());
                position = at + 1;
                if buffer[at] == 0x0d && buffer.get(position) == Some(&0x0a) {
                    position += 1;
                }
                continue;
            }
        }
        if closed {
            if position < buffer.len() {
                lines.push(buffer[position..].to_vec());
            }
            return lines;
        }
        if buffer.len() == capacity {
            if position > 0 {
                buffer.drain(..position);
                position = 0;
            } else {
                capacity *= 2;
            }
        }
        let space = capacity - buffer.len();
        let available = units.len() - input;
        if available < space && malformed {
            // Reader.read(char[]) throws before Reader.read(CharBuffer) copies
            // that call's output, even when a valid prefix was decoded first.
            closed = true;
        } else {
            let count = available.min(space);
            buffer.extend_from_slice(&units[input..input + count]);
            input += count;
            if input == units.len() && !malformed {
                closed = true;
            }
        }
    }
}
