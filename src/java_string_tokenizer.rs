pub type JavaTokenizerText = __JAVA_TOKENIZER_TEXT__;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StringTokenizer {
    text: JavaTokenizerText,
    delimiters: Option<Vec<u32>>,
    return_delimiters: bool,
    position: usize,
}

impl Default for StringTokenizer {
    fn default() -> Self {
        Self::new_1(JavaTokenizerText::default())
    }
}

impl StringTokenizer {
    pub fn new_1(text: impl Into<JavaTokenizerText>) -> Self {
        Self::new_2(text, " \t\n\r\u{000c}")
    }

    pub fn new_2(
        text: impl Into<JavaTokenizerText>,
        delimiters: impl Into<JavaTokenizerText>,
    ) -> Self {
        Self::new_3(text, delimiters, false)
    }

    pub fn new_3(
        text: impl Into<JavaTokenizerText>,
        delimiters: impl Into<JavaTokenizerText>,
        return_delimiters: bool,
    ) -> Self {
        Self::with_text(text.into(), Some(delimiters.into()), return_delimiters)
    }

    pub fn new_1_result(text: Option<JavaTokenizerText>) -> Result<Self, JavaException> {
        Self::new_2_result(text, Some(" \t\n\r\u{000c}".into()))
    }

    pub fn new_2_result(
        text: Option<JavaTokenizerText>,
        delimiters: Option<JavaTokenizerText>,
    ) -> Result<Self, JavaException> {
        Self::new_3_result(text, delimiters, false)
    }

    pub fn new_3_result(
        text: Option<JavaTokenizerText>,
        delimiters: Option<JavaTokenizerText>,
        return_delimiters: bool,
    ) -> Result<Self, JavaException> {
        let text = text.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot invoke \"String.length()\" because \"str\" is null",
            )
        })?;
        Ok(Self::with_text(text, delimiters, return_delimiters))
    }

    fn with_text(
        text: JavaTokenizerText,
        delimiters: Option<JavaTokenizerText>,
        return_delimiters: bool,
    ) -> Self {
        let delimiters = delimiters.map(|delimiters| {
            let text = delimiters.java_text_view();
            char::decode_utf16(text.units().iter().copied())
                .map(|code| match code {
                    Ok(character) => u32::from(character),
                    Err(error) => u32::from(error.unpaired_surrogate()),
                })
                .collect()
        });
        Self {
            text,
            delimiters,
            return_delimiters,
            position: 0,
        }
    }

    fn token_range(
        &self,
        text: &[u16],
        mut start: usize,
    ) -> Result<Option<std::ops::Range<usize>>, JavaException> {
        let delimiters = self.delimiters.as_deref().ok_or_else(|| {
            JavaException::from_open_cause_constructor("NullPointerException", None)
        })?;
        let delimiter_size = |index| {
            let (point, size) = java_tokenizer_point_at(text, index);
            delimiters.contains(&point).then_some(size)
        };
        if !self.return_delimiters {
            while start < text.len() {
                let Some(size) = delimiter_size(start) else {
                    break;
                };
                start += size;
            }
        }
        if start == text.len() {
            return Ok(None);
        }
        if let Some(size) = delimiter_size(start) {
            return Ok(Some(start..start + size));
        }
        let mut end = start;
        while end < text.len() && delimiter_size(end).is_none() {
            end += java_tokenizer_point_at(text, end).1;
        }
        Ok(Some(start..end))
    }

    pub fn count_tokens_result(&self) -> Result<i32, JavaException> {
        let text = self.text.java_text_view();
        let mut position = self.position;
        let mut count = 0;
        while position < text.units().len() {
            let Some(range) = self.token_range(text.units(), position)? else {
                break;
            };
            position = range.end;
            count += 1;
        }
        Ok(count)
    }

    pub fn has_more_tokens_result(&self) -> Result<bool, JavaException> {
        let text = self.text.java_text_view();
        Ok(self.token_range(text.units(), self.position)?.is_some())
    }

    pub fn next_token_result(&mut self) -> Result<JavaTokenizerText, JavaException> {
        let text = self.text.java_text_view();
        let range = self
            .token_range(text.units(), self.position)?
            .ok_or_else(|| {
                JavaException::from_open_cause_constructor("NoSuchElementException", None)
            })?;
        self.position = range.end;
        __JAVA_TOKENIZER_SUBSTRING__
    }

    pub fn next_element_result(&mut self) -> Result<JavaTokenizerText, JavaException> {
        self.next_token_result()
    }

    pub fn count_tokens(&self) -> i32 {
        self.count_tokens_result()
            .unwrap_or_else(|error| std::panic::panic_any(error))
    }

    pub fn has_more_tokens(&self) -> bool {
        self.has_more_tokens_result()
            .unwrap_or_else(|error| std::panic::panic_any(error))
    }

    pub fn has_more_elements(&self) -> bool {
        self.has_more_tokens()
    }

    pub fn next_token(&mut self) -> JavaTokenizerText {
        self.next_token_result()
            .unwrap_or_else(|error| std::panic::panic_any(error))
    }

    pub fn next_element(&mut self) -> JavaTokenizerText {
        self.next_token()
    }
}

fn java_tokenizer_point_at(text: &[u16], index: usize) -> (u32, usize) {
    let high = text[index];
    if (0xd800..=0xdbff).contains(&high) {
        if let Some(&low) = text.get(index + 1) {
            if (0xdc00..=0xdfff).contains(&low) {
                return (
                    0x10000 + (u32::from(high - 0xd800) << 10) + u32::from(low - 0xdc00),
                    2,
                );
            }
        }
    }
    (u32::from(high), 1)
}

impl std::fmt::Display for StringTokenizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "java.util.StringTokenizer@0")
    }
}
