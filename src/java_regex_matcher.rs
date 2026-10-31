// Canonical mutable Matcher header. Calls release the header lock before any
// CharSequence operation; the sequence itself remains a live Java reference.
#[derive(Clone)]
pub struct JavaMatcherCarrier<I> {
    state: std::sync::Arc<std::sync::Mutex<JavaMatcherState<I>>>,
}
pub type Matcher = JavaMatcherCarrier<CharSequence>;
pub type JavaLocalMatcher = JavaMatcherCarrier<JavaLocalCharSequence>;
pub type JavaSyncMatcher = JavaMatcherCarrier<JavaSyncCharSequence>;
impl<I> std::fmt::Debug for JavaMatcherCarrier<I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Matcher")
            .field(&self.java_reference_identity())
            .finish()
    }
}
struct JavaMatcherState<I> {
    pattern: Pattern,
    program: Option<std::sync::Arc<JavaRegexProgram>>,
    names: std::collections::BTreeMap<String, usize>,
    input: I,
    limit: usize,
    first: Option<usize>,
    last: usize,
    groups: Vec<Option<(usize, usize)>>,
    append_position: usize,
    fold_ascii: bool,
}
impl<I> JavaReferenceIdentity for JavaMatcherCarrier<I> {
    fn java_reference_identity(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.state).cast()
    }
}
impl<I> PartialEq for JavaMatcherCarrier<I> {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.state, &other.state)
    }
}
impl<I> Eq for JavaMatcherCarrier<I> {}
impl<I> std::hash::Hash for JavaMatcherCarrier<I> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(std::sync::Arc::as_ptr(&self.state), state)
    }
}
impl<I: JavaSequenceAccess + Clone + Default> Default for JavaMatcherCarrier<I> {
    fn default() -> Self {
        Self::from_pattern_input(Pattern::compile_static(""), I::default())
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
}

struct JavaMatcherInput<I> {
    input: I,
    limit: usize,
    fold_ascii: bool,
}
impl<I: JavaSequenceAccess> JavaRegexInput for JavaMatcherInput<I> {
    type Error = JavaException;
    fn len(&self) -> usize {
        self.limit
    }
    fn source_len(&self) -> Result<usize, JavaException> {
        java_sequence_region_length(&self.input)
    }
    fn unit_at(&self, index: usize) -> Result<u16, JavaException> {
        let value = self
            .input
            .java_sequence_char_at_result(index as i32)?
            .as_u16();
        Ok(if self.fold_ascii && (0x41..=0x5a).contains(&value) {
            value + 0x20
        } else {
            value
        })
    }
}

// Concrete reference arguments keep the original JavaString handle. Option
// carries Java null through all argument evaluation into the native operation.
pub trait JavaRegexTextArgument {
    fn java_regex_text_argument(self) -> Option<JavaString>;
}
impl JavaRegexTextArgument for JavaString {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        Some(self)
    }
}
impl JavaRegexTextArgument for &JavaString {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        Some(self.clone())
    }
}
impl JavaRegexTextArgument for &str {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        Some(JavaString::from(self))
    }
}
impl JavaRegexTextArgument for String {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        Some(JavaString::from(self))
    }
}
impl JavaRegexTextArgument for &String {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        Some(JavaString::from(self.as_str()))
    }
}
impl<T: JavaRegexTextArgument> JavaRegexTextArgument for Option<T> {
    fn java_regex_text_argument(self) -> Option<JavaString> {
        self.and_then(JavaRegexTextArgument::java_regex_text_argument)
    }
}

pub enum JavaRegexGroupSelector {
    Index(i32),
    Name(Option<JavaString>),
}
pub trait JavaRegexGroupKey {
    fn java_regex_group_selector(self) -> JavaRegexGroupSelector;
}
impl JavaRegexGroupKey for i32 {
    fn java_regex_group_selector(self) -> JavaRegexGroupSelector {
        JavaRegexGroupSelector::Index(self)
    }
}
macro_rules! java_regex_name_key {
    ($ty:ty) => {
        impl JavaRegexGroupKey for $ty {
            fn java_regex_group_selector(self) -> JavaRegexGroupSelector {
                JavaRegexGroupSelector::Name(self.java_regex_text_argument())
            }
        }
    };
}
java_regex_name_key!(String);
java_regex_name_key!(&str);
java_regex_name_key!(&String);
java_regex_name_key!(JavaString);
java_regex_name_key!(&JavaString);
impl<T: JavaRegexTextArgument> JavaRegexGroupKey for Option<T> {
    fn java_regex_group_selector(self) -> JavaRegexGroupSelector {
        JavaRegexGroupSelector::Name(self.java_regex_text_argument())
    }
}

fn java_regex_error_name(prefix: &str, name: &JavaString, suffix: &str) -> JavaException {
    let mut units = prefix.encode_utf16().collect::<Vec<_>>();
    units.extend_from_slice(name.units());
    units.extend(suffix.encode_utf16());
    JavaException::new("IllegalArgumentException", java_regex_error_text(units))
}
fn java_regex_error_text(units: Vec<u16>) -> __JAVA_REGEX_EXCEPTION_TEXT__ {
    __JAVA_REGEX_EXCEPTION_VALUE__
}

impl<I: JavaSequenceAccess + Clone> JavaMatcherCarrier<I> {
    fn from_pattern_input(pattern: Pattern, input: I) -> Result<Self, JavaException> {
        let limit = java_sequence_region_length(&input)?;
        let fold_ascii = pattern.state.fold_ascii;
        let program = pattern.state.program.clone();
        let names = pattern.state.names.clone();
        let groups = vec![None; pattern.state.group_count + 1];
        Ok(Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(JavaMatcherState {
                pattern,
                program,
                names,
                input,
                limit,
                first: None,
                last: 0,
                groups,
                append_position: 0,
                fold_ascii,
            })),
        })
    }
    pub fn pattern(&self) -> Pattern {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .pattern
            .clone()
    }
    pub fn group_count(&self) -> i32 {
        (self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .groups
            .len()
            - 1) as i32
    }
    fn search_result(&self, start: usize, full: bool) -> Result<bool, JavaException> {
        let (program, input) = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            state.first = Some(start);
            state.groups.fill(None);
            (
                state.program.clone(),
                JavaMatcherInput {
                    input: state.input.clone(),
                    limit: state.limit,
                    fold_ascii: state.fold_ascii,
                },
            )
        };
        let matched = match program {
            Some(program) => java_regex_search_program(&program, &input, full, start)?,
            None => None,
        };
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(matched) = matched {
            state.first = Some(matched.start);
            state.last = matched.end;
            state.groups[0] = Some((matched.start, matched.end));
            for (index, group) in matched.groups.into_iter().enumerate() {
                state.groups[index + 1] = group;
            }
            Ok(true)
        } else {
            state.first = None;
            Ok(false)
        }
    }
    pub fn find_result(&self) -> Result<bool, JavaException> {
        let start = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let start = state.last + usize::from(state.first == Some(state.last));
            if start > state.limit {
                state.groups.fill(None);
                return Ok(false);
            }
            start
        };
        self.search_result(start, false)
    }
    pub fn find(&self) -> bool {
        self.find_result()
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn matches_result(&self) -> Result<bool, JavaException> {
        self.search_result(0, true)
    }
    pub fn matches(&self) -> bool {
        self.matches_result()
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn reset_result(&self) -> Result<Self, JavaException> {
        let input = self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .input
            .clone();
        let limit = java_sequence_region_length(&input)?;
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        state.limit = limit;
        state.first = None;
        state.last = 0;
        state.groups.fill(None);
        state.append_position = 0;
        Ok(self.clone())
    }
    pub fn reset(&self) -> Self {
        self.reset_result()
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn find_from_result(&self, index: i32) -> Result<bool, JavaException> {
        let input = self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .input
            .clone();
        if index < 0 || index as usize > java_sequence_region_length(&input)? {
            return Err(JavaException::new(
                "IndexOutOfBoundsException",
                "Illegal start index",
            ));
        }
        self.reset_result()?;
        self.search_result(index as usize, false)
    }
    fn group_slot(
        &self,
        key: JavaRegexGroupSelector,
        position: bool,
    ) -> Result<(I, Option<(usize, usize)>), JavaException> {
        let name = match &key {
            JavaRegexGroupSelector::Name(None) => {
                return Err(JavaException::new("NullPointerException", "Group name"))
            }
            JavaRegexGroupSelector::Name(Some(name)) => Some(name),
            _ => None,
        };
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.first.is_none() {
            return Err(JavaException::new(
                "IllegalStateException",
                if position {
                    "No match available"
                } else {
                    "No match found"
                },
            ));
        }
        let index = if let Some(name) = name {
            let scalar = String::from_utf16(name.units()).ok();
            scalar
                .and_then(|name| state.names.get(&name).copied())
                .ok_or_else(|| java_regex_error_name("No group with name <", name, ">"))?
        } else if let JavaRegexGroupSelector::Index(index) = key {
            if index < 0 || index as usize >= state.groups.len() {
                return Err(JavaException::new(
                    "IndexOutOfBoundsException",
                    format!("No group {index}"),
                ));
            }
            index as usize
        } else {
            unreachable!()
        };
        Ok((state.input.clone(), state.groups[index]))
    }
    pub fn group_result<T: JavaRegexGroupKey>(
        &self,
        key: T,
    ) -> Result<Option<JavaString>, JavaException> {
        let (input, span) = self.group_slot(key.java_regex_group_selector(), false)?;
        span.map(|(start, end)| java_sequence_capture_text(&input, start, end))
            .transpose()
            .map(Option::flatten)
    }
    pub fn group<T: JavaRegexGroupKey>(&self, key: T) -> Option<JavaString> {
        self.group_result(key)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn group_zero_result(&self) -> Result<Option<JavaString>, JavaException> {
        self.group_result(0)
    }
    pub fn group_index_result(&self, index: i32) -> Result<Option<JavaString>, JavaException> {
        self.group_result(index)
    }
    pub fn group_name_result<T: JavaRegexTextArgument>(
        &self,
        name: T,
    ) -> Result<Option<JavaString>, JavaException> {
        self.group_result(name.java_regex_text_argument())
    }
    pub fn start_result(&self) -> Result<i32, JavaException> {
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .first
            .map(|value| value as i32)
            .ok_or_else(|| JavaException::new("IllegalStateException", "No match available"))
    }
    pub fn end_result(&self) -> Result<i32, JavaException> {
        let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.first.is_none() {
            Err(JavaException::new(
                "IllegalStateException",
                "No match available",
            ))
        } else {
            Ok(state.last as i32)
        }
    }
    pub fn start(&self) -> i32 {
        self.start_result()
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn end(&self) -> i32 {
        self.end_result()
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn start_index_result(&self, index: i32) -> Result<i32, JavaException> {
        Ok(self
            .group_slot(JavaRegexGroupSelector::Index(index), true)?
            .1
            .map_or(-1, |span| span.0 as i32))
    }
    pub fn end_index_result(&self, index: i32) -> Result<i32, JavaException> {
        Ok(self
            .group_slot(JavaRegexGroupSelector::Index(index), true)?
            .1
            .map_or(-1, |span| span.1 as i32))
    }
    fn expand_replacement(
        &self,
        replacement: Option<&JavaString>,
    ) -> Result<Vec<u16>, JavaException> {
        let replacement = replacement.ok_or_else(|| {
            JavaException::new(
                "NullPointerException",
                "Cannot invoke \"String.length()\" because \"replacement\" is null",
            )
        })?;
        let text = replacement.units();
        let mut output = Vec::new();
        let mut offset = 0;
        while offset < text.len() {
            let unit = text[offset];
            offset += 1;
            if unit == 0x5c {
                let escaped = *text.get(offset).ok_or_else(|| {
                    JavaException::new(
                        "IllegalArgumentException",
                        "character to be escaped is missing",
                    )
                })?;
                output.push(escaped);
                offset += 1;
                continue;
            }
            if unit != 0x24 {
                output.push(unit);
                continue;
            }
            let first = *text.get(offset).ok_or_else(|| {
                JavaException::new(
                    "IllegalArgumentException",
                    "Illegal group reference: group index is missing",
                )
            })?;
            let group = if first == 0x7b {
                offset += 1;
                let begin = offset;
                while text
                    .get(offset)
                    .is_some_and(|unit| matches!(unit,0x30..=0x39|0x41..=0x5a|0x61..=0x7a))
                {
                    offset += 1;
                }
                if begin == offset {
                    return Err(JavaException::new(
                        "IllegalArgumentException",
                        "named capturing group has 0 length name",
                    ));
                }
                if text.get(offset) != Some(&0x7d) {
                    return Err(JavaException::new(
                        "IllegalArgumentException",
                        "named capturing group is missing trailing '}'",
                    ));
                }
                let name = String::from_utf16(&text[begin..offset]).expect("ASCII group name");
                offset += 1;
                if (0x30..=0x39).contains(&text[begin]) {
                    return Err(JavaException::new(
                        "IllegalArgumentException",
                        format!("capturing group name {{{name}}} starts with digit character"),
                    ));
                }
                self.state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .names
                    .get(&name)
                    .copied()
                    .ok_or_else(|| {
                        JavaException::new(
                            "IllegalArgumentException",
                            format!("No group with name {{{name}}}"),
                        )
                    })?
            } else {
                if !(0x30..=0x39).contains(&first) {
                    return Err(JavaException::new(
                        "IllegalArgumentException",
                        "Illegal group reference",
                    ));
                }
                let mut group = (first - 0x30) as usize;
                offset += 1;
                let count = self.group_count() as usize;
                while let Some(unit @ 0x30..=0x39) = text.get(offset) {
                    let Some(candidate) = group
                        .checked_mul(10)
                        .and_then(|group| group.checked_add((unit - 0x30) as usize))
                    else {
                        break;
                    };
                    if candidate > count {
                        break;
                    }
                    group = candidate;
                    offset += 1;
                }
                if group > count {
                    return Err(JavaException::new(
                        "IndexOutOfBoundsException",
                        format!("No group {group}"),
                    ));
                }
                group
            };
            let (input, span) =
                self.group_slot(JavaRegexGroupSelector::Index(group as i32), false)?;
            if let Some((start, end)) = span {
                java_sequence_append_range(&input, &mut output, start, end)?;
            }
        }
        Ok(output)
    }
    pub fn replace_all_nullable_result<T: JavaRegexTextArgument>(
        &self,
        replacement: T,
    ) -> Result<Option<JavaString>, JavaException> {
        let replacement = replacement.java_regex_text_argument();
        self.reset_result()?;
        if !self.find_result()? {
            let input = {
                self.state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .input
                    .clone()
            };
            return input.java_sequence_text_result();
        }
        let mut output = Vec::new();
        let mut emitted = 0;
        loop {
            let expanded = self.expand_replacement(replacement.as_ref())?;
            let (input, start, end) = {
                let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
                (state.input.clone(), state.first.unwrap(), state.last)
            };
            java_sequence_append_range(&input, &mut output, emitted, start)?;
            output.extend(expanded);
            emitted = end;
            self.state
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .append_position = end;
            if !self.find_result()? {
                break;
            }
        }
        let input = self
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .input
            .clone();
        let end = java_sequence_region_length(&input)?;
        java_sequence_append_range(&input, &mut output, emitted, end)?;
        Ok(Some(if output.is_empty() {
            JavaString::intern_literal("")
        } else {
            JavaString::from_units(output)
        }))
    }
    pub fn replace_first_nullable_result<T: JavaRegexTextArgument>(
        &self,
        replacement: T,
    ) -> Result<Option<JavaString>, JavaException> {
        let replacement = replacement
            .java_regex_text_argument()
            .ok_or_else(|| JavaException::new("NullPointerException", "replacement"))?;
        self.reset_result()?;
        if !self.find_result()? {
            let input = {
                self.state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .input
                    .clone()
            };
            return input.java_sequence_text_result();
        }
        let expanded = self.expand_replacement(Some(&replacement))?;
        let (input, start, end) = {
            let state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            (state.input.clone(), state.first.unwrap(), state.last)
        };
        let mut output = Vec::new();
        java_sequence_append_range(&input, &mut output, 0, start)?;
        output.extend(expanded);
        java_sequence_append_range(
            &input,
            &mut output,
            end,
            java_sequence_region_length(&input)?,
        )?;
        self.state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .append_position = end;
        Ok(Some(if output.is_empty() {
            JavaString::intern_literal("")
        } else {
            JavaString::from_units(output)
        }))
    }
}

// Compatibility entrypoints are confined to native-only inputs, whose text is
// always non-null. Source-capable carriers use the checked nullable operations.
impl JavaMatcherCarrier<CharSequence> {
    pub fn replace_all_result<T: JavaRegexTextArgument>(
        &self,
        replacement: T,
    ) -> Result<JavaString, JavaException> {
        self.replace_all_nullable_result(replacement)
            .map(|value| value.expect("native CharSequence text is non-null"))
    }
    pub fn replace_first_result<T: JavaRegexTextArgument>(
        &self,
        replacement: T,
    ) -> Result<JavaString, JavaException> {
        self.replace_first_nullable_result(replacement)
            .map(|value| value.expect("native CharSequence text is non-null"))
    }
    pub fn replace_all<T: JavaRegexTextArgument>(&self, replacement: T) -> JavaString {
        self.replace_all_result(replacement)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
    pub fn replace_first<T: JavaRegexTextArgument>(&self, replacement: T) -> JavaString {
        self.replace_first_result(replacement)
            .unwrap_or_else(|error| panic!("uncaught Java exception: {:?}", error))
    }
}
