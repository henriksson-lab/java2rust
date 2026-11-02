// A Pattern is an immutable Java reference. Its original String and compiled
// metadata are shared by every field read, returned handle and derived Matcher.
#[derive(Clone, Debug)]
pub struct Pattern {
    state: std::sync::Arc<JavaPatternState>,
}
#[derive(Debug)]
struct JavaPatternState {
    text: JavaString,
    flags: i32,
    program: Option<std::sync::Arc<JavaRegexProgram>>,
    names: std::collections::BTreeMap<String, usize>,
    group_count: usize,
    fold_ascii: bool,
}
impl JavaReferenceIdentity for Pattern {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.state).cast()
    }
}
impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
    }
}
impl Eq for Pattern {}
impl std::hash::Hash for Pattern {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(std::sync::Arc::as_ptr(&self.state), state)
    }
}
impl Default for Pattern {
    fn default() -> Self {
        Self::compile_static("")
    }
}
impl Pattern {
    pub const UNIX_LINES: i32 = 0x01;
    pub const CASE_INSENSITIVE: i32 = 0x02;
    pub const COMMENTS: i32 = 0x04;
    pub const MULTILINE: i32 = 0x08;
    pub const LITERAL: i32 = 0x10;
    pub const DOTALL: i32 = 0x20;
    pub const UNICODE_CASE: i32 = 0x40;
    pub const CANON_EQ: i32 = 0x80;
    pub const UNICODE_CHARACTER_CLASS: i32 = 0x100;

    // Compatibility entrypoints are ordinary factories, never Rust consts.
    // Java static/enum storage owns initialization and retains each result.
    pub fn compile_static(pattern: &'static str) -> Self {
        Self::compile(JavaString::intern_literal(pattern))
    }
    pub fn compile_static_with_flags(pattern: &'static str, flags: i32) -> Self {
        Self::compile_2(JavaString::intern_literal(pattern), flags)
    }
    pub fn compile<T: JavaRegexTextArgument>(pattern: T) -> Self {
        Self::compile_result(pattern)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn compile_2<T: JavaRegexTextArgument>(pattern: T, flags: i32) -> Self {
        Self::compile_result_2(pattern, flags)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn compile_unchecked<T: JavaRegexTextArgument>(pattern: T) -> Self {
        Self::compile(pattern)
    }
    pub fn compile_result<T: JavaRegexTextArgument>(pattern: T) -> Result<Self, JavaException> {
        Self::compile_result_2(pattern, 0)
    }
    pub fn compile_result_2<T: JavaRegexTextArgument>(
        pattern: T,
        mut flags: i32,
    ) -> Result<Self, JavaException> {
        if flags & !0x1ff != 0 {
            return Err(JavaException::new(
                "IllegalArgumentException",
                format!("Unknown flag 0x{:x}", flags as u32),
            ));
        }
        let text = pattern.java_regex_text_argument().ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot invoke \"String.isEmpty()\" because \"this.pattern\" is null",
            )
        })?;
        if flags & Self::UNICODE_CHARACTER_CLASS != 0 {
            flags |= Self::UNICODE_CASE;
        }
        let fold_ascii = flags & Self::CASE_INSENSITIVE != 0;
        let mut units = text.units().to_vec();
        if fold_ascii {
            for unit in &mut units {
                if (0x41..=0x5a).contains(unit) {
                    *unit += 0x20;
                }
            }
        }
        let parsed = if flags & Self::LITERAL != 0 {
            let mut pieces = Vec::new();
            let mut offset = 0;
            while offset < units.len() {
                let (symbol, width) =
                    java_regex_codepoint_at(&units, offset).expect("valid code-unit origin");
                pieces.push(JavaRegexPiece {
                    atom: JavaRegexAtom::Literal(symbol),
                    min: 1,
                    max: Some(1),
                    quantified: false,
                });
                offset += width;
            }
            Some((vec![pieces], 0, std::collections::BTreeMap::new()))
        } else {
            java_pattern_validate_syntax(&String::from_utf16_lossy(text.units()))?;
            java_regex_parse_units(&units)
        };
        // The existing parser does not yet cover the full JDK grammar. Retain
        // that explicit unfinished boundary while moving metadata ownership;
        // never manufacture a literal program for unsupported regex syntax.
        let (program, group_count, names) = match parsed {
            Some((alternatives, count, names)) => (
                Some(std::sync::Arc::new(java_regex_compile_with_literal_search(
                    &alternatives,
                    count,
                    !fold_ascii,
                ))),
                count,
                names,
            ),
            None => (None, 0, std::collections::BTreeMap::new()),
        };
        Ok(Self {
            state: std::sync::Arc::new(JavaPatternState {
                text,
                flags,
                program,
                names,
                group_count,
                fold_ascii,
            }),
        })
    }
    pub fn pattern(&self) -> JavaString {
        self.state.text.clone()
    }
    pub fn to_string(&self) -> JavaString {
        self.state.text.clone()
    }
    pub fn flags(&self) -> i32 {
        self.state.flags
    }
    // A valid but unimplemented regex is a translator backend boundary, not
    // a Java no-match and not a PatternSyntaxException.
    fn require_split_program(&self) {
        if self.state.program.is_none() {
            unimplemented!("Java regex backend cannot execute this valid pattern for split");
        }
    }
    pub fn split_sequence_default_result<I: JavaSequenceAccess + Clone>(
        &self, input: Option<I>,
    ) -> Result<Vec<Option<JavaString>>, JavaException> {
        self.split_sequence_result(input, 0)
    }
    pub fn split_sequence_result<I: JavaSequenceAccess + Clone>(
        &self, input: Option<I>, limit: i32,
    ) -> Result<Vec<Option<JavaString>>, JavaException> {
        let input = input.ok_or_else(|| JavaException::new("NullPointerException", "Pattern.split input is null"))?;
        let matcher = self.matcher_sequence_result(Some(input.clone()))?;
        self.require_split_program();
        let limited = limit > 0;
        let mut index = 0usize;
        let mut parts = Vec::new();
        // Even once the returned tail is captured, Java continues find().
        // A live CharSequence may throw or mutate during those later reads.
        while matcher.find_result()? {
            let start = matcher.start_result()? as usize;
            let end = matcher.end_result()? as usize;
            if !limited || parts.len() < (limit - 1) as usize {
                if index == 0 && start == 0 && end == 0 { continue; }
                parts.push(java_sequence_capture_text(&input, index, start)?);
                index = end;
            } else if parts.len() == (limit - 1) as usize {
                let length = input.java_sequence_length_result()? as usize;
                parts.push(java_sequence_capture_text(&input, index, length)?);
                index = end;
            }
        }
        if index == 0 {
            // No-match and the empty-prefix limit branch use the original
            // input's toString, not subSequence(0,length).toString.
            return Ok(vec![input.java_sequence_text_result()?]);
        }
        if !limited || parts.len() < limit as usize {
            let length = input.java_sequence_length_result()? as usize;
            parts.push(java_sequence_capture_text(&input, index, length)?);
        }
        if limit == 0 {
            while let Some(part) = parts.last() {
                // Pattern.split invokes String.equals("") on each tail
                // cell it inspects. A user CharSequence.toString may legally
                // return null; only this matched, limit-zero trim dereferences
                // it. Other limits and the no-match early return retain null.
                let part = part.as_ref().ok_or_else(|| JavaException::new(
                    "NullPointerException", "Pattern.split trailing String is null",
                ))?;
                if !part.is_empty() { break; }
                parts.pop();
            }
        }
        Ok(parts)
    }
    pub fn matcher_sequence_result<I: JavaSequenceAccess + Clone>(
        &self,
        input: Option<I>,
    ) -> Result<JavaMatcherCarrier<I>, JavaException> {
        let input = input.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot invoke \"java.lang.CharSequence.length()\" because \"this.text\" is null",
            )
        })?;
        JavaMatcherCarrier::from_pattern_input(self.clone(), input)
    }
    pub fn matcher<S: Into<CharSequence>>(&self, input: S) -> Matcher {
        Matcher::from_pattern_input(self.clone(), input.into())
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn matcher_result<S: Into<CharSequence>>(
        &self,
        input: Option<S>,
    ) -> Result<Matcher, JavaException> {
        let input = input.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot invoke \"java.lang.CharSequence.length()\" because \"this.text\" is null",
            )
        })?;
        Matcher::from_pattern_input(self.clone(), input.into())
    }
}
impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf16_lossy(self.state.text.units()))
    }
}
