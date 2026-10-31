use crate::data::{Dictionary, WordProfile, supplementary_value};

impl Dictionary {
    fn next_state(&self, state: usize, column: i32) -> i32 {
        let flags = self.row_flags_index.get(state);
        let populated = if flags < 0 {
            column == -flags
        } else {
            let bits = self.row_flags.get((flags + (column >> 5)) as usize);
            bits as u32 & (1u32 << (column & 31)) != 0
        };
        if !populated {
            return 0;
        }
        let row = self.row_index.get(state);
        let column = column + self.row_shifts.get(state);
        self.table
            .get(row as usize * self.num_columns + column as usize)
    }
    fn next_character(&self, state: usize, point: u32) -> i32 {
        let column = if point <= 0xffff {
            self.columns.get(point as u16)
        } else {
            supplementary_value(self.supplementary_columns, point)
        };
        self.next_state(state, column)
    }
}

pub(crate) fn point_at(input: &[u16], index: usize) -> (u32, usize) {
    let first = input[index];
    if (0xd800..=0xdbff).contains(&first)
        && input
            .get(index + 1)
            .is_some_and(|u| (0xdc00..=0xdfff).contains(u))
    {
        (
            0x10000 + ((first as u32 - 0xd800) << 10) + input[index + 1] as u32 - 0xdc00,
            2,
        )
    } else {
        (first as u32, 1)
    }
}

impl WordProfile {
    fn category(&self, point: u32) -> i32 {
        if point <= 0xffff {
            self.categories.get(point as u16)
        } else {
            supplementary_value(self.supplementary_categories, point)
        }
    }

    /// The superclass rule scan, also required before dictionary segmentation.
    /// Its dictionary count includes lookahead, matching the JVM scan contract.
    pub(crate) fn raw_next(&self, input: &[u16], start: usize) -> Option<(usize, usize)> {
        if start == input.len() {
            return None;
        }
        let mut result = start + point_at(input, start).1;
        let mut lookahead = 0;
        let mut state = 1usize;
        let mut cursor = start;
        let mut dictionary_count = 0;
        while cursor < input.len() && point_at(input, cursor).0 != 0xffff && state != 0 {
            let (point, width) = point_at(input, cursor);
            let category = self.category(point);
            if category != -1 {
                if self
                    .dictionary
                    .as_ref()
                    .is_some_and(|d| d.categories.get(category as usize) != 0)
                {
                    dictionary_count += 1;
                }
                state = self
                    .states
                    .get(state * self.num_categories + category as usize)
                    as usize;
            }
            if self.lookahead.get(state) != 0 {
                if self.ends.get(state) != 0 {
                    result = lookahead;
                } else {
                    lookahead = cursor + width;
                }
            } else if self.ends.get(state) != 0 {
                result = cursor + width;
            }
            cursor += width;
        }
        if (cursor == input.len() || point_at(input, cursor).0 == 0xffff)
            && lookahead == input.len()
        {
            result = lookahead;
        }
        assert!(
            result > start && result <= input.len(),
            "invalid pinned word-rule progress"
        );
        Some((result, dictionary_count))
    }
}

pub(crate) struct Cursor<'a> {
    pub input: &'a [u16],
    pub profile: &'static WordProfile,
    position: usize,
    cached: Option<usize>,
    dictionary_breaks: Vec<usize>,
    dictionary_position: usize,
}
impl<'a> Cursor<'a> {
    pub fn new(input: &'a [u16], profile: &'static WordProfile) -> Self {
        Self {
            input,
            profile,
            position: 0,
            cached: None,
            dictionary_breaks: Vec::new(),
            dictionary_position: 0,
        }
    }
    fn current(&self) -> u32 {
        if self.position == self.input.len() {
            0xffff
        } else {
            point_at(self.input, self.position).0
        }
    }
    fn previous_point(&mut self) -> u32 {
        if self.position == 0 {
            return 0xffff;
        }
        self.position -= 1;
        let last = self.input[self.position];
        if (0xdc00..=0xdfff).contains(&last)
            && self.position > 0
            && (0xd800..=0xdbff).contains(&self.input[self.position - 1])
        {
            self.position -= 1;
            point_at(self.input, self.position).0
        } else {
            last as u32
        }
    }
    fn next_point(&mut self) -> u32 {
        if self.position == self.input.len() {
            return 0xffff;
        }
        let next = self.position + point_at(self.input, self.position).1;
        // The JVM's helper reports DONE at the end without advancing its
        // CharacterIterator. Backward resynchronization depends on this.
        if next >= self.input.len() {
            return 0xffff;
        }
        self.position = next;
        self.current()
    }
    fn previous_rule(&mut self) -> usize {
        let mut state = 1usize;
        let mut category = 0;
        let mut prior_category = 0;
        let mut point = self.current();
        while point != 0xffff && state != 0 {
            prior_category = category;
            category = self.profile.category(point);
            if category != -1 {
                state = self
                    .profile
                    .backwards
                    .get(state * self.profile.num_categories + category as usize)
                    as usize;
            }
            point = self.previous_point();
        }
        if point != 0xffff {
            self.next_point();
            if prior_category != -1 {
                self.next_point();
            }
        }
        self.position
    }
    fn next_rule(&mut self) -> Option<usize> {
        if self.dictionary_breaks.is_empty()
            || self.dictionary_position == self.dictionary_breaks.len() - 1
        {
            let start = self.position;
            let Some((next, count)) = self.profile.raw_next(self.input, start) else {
                self.dictionary_breaks.clear();
                return None;
            };
            self.position = next;
            if count > 1 && next - start > 1 {
                self.divide_dictionary_range(start, next);
            } else {
                self.dictionary_breaks.clear();
                return Some(next);
            }
        }
        self.dictionary_position += 1;
        self.position = self.dictionary_breaks[self.dictionary_position];
        Some(self.position)
    }
    fn divide_dictionary_range(&mut self, start: usize, end: usize) {
        let dictionary = self.profile.dictionary.as_ref().unwrap();
        self.position = start;
        loop {
            let category = self.profile.category(self.current());
            if category != -1 && dictionary.categories.get(category as usize) != 0 {
                break;
            }
            self.next_point();
        }
        let mut breaks = Vec::new();
        let mut possible = Vec::new();
        let mut rejected = Vec::new();
        let mut state = 0;
        let mut farthest = self.position;
        let mut best: Option<Vec<usize>> = None;
        let mut restored_best = false;
        let mut point = self.current();
        loop {
            if dictionary.next_state(state as usize, 0) == -1 {
                possible.push(self.position);
            }
            state = dictionary.next_character(state as usize, point);
            if state == -1 {
                breaks.push(self.position);
                break;
            }
            if state == 0 || self.position >= end {
                if self.position > farthest {
                    farthest = self.position;
                    best = Some(breaks.clone());
                    restored_best = false;
                }
                while possible.last().is_some_and(|p| rejected.contains(p)) {
                    possible.pop();
                }
                if let Some(next) = possible.pop() {
                    while breaks.last().is_some_and(|p| next < *p) {
                        rejected.push(breaks.pop().unwrap());
                    }
                    breaks.push(next);
                    self.position = next;
                } else if best.is_some() || restored_best {
                    if let Some(saved) = best.take() {
                        breaks = saved;
                        restored_best = true;
                    }
                    // Once restored, the saved Java Stack aliases the current
                    // stack: later pushes/pops also change the retained path.
                    if farthest >= end {
                        break;
                    }
                    self.position = farthest + 1;
                } else {
                    if breaks.last() != Some(&self.position) && self.position != start {
                        breaks.push(self.position);
                    }
                    self.next_point();
                    breaks.push(self.position);
                }
                point = self.current();
                if self.position >= end {
                    break;
                }
            } else {
                point = self.next_point();
            }
        }
        breaks.pop();
        breaks.push(end);
        self.dictionary_breaks = Vec::with_capacity(breaks.len() + 1);
        self.dictionary_breaks.push(start);
        self.dictionary_breaks.extend(breaks);
        self.dictionary_position = 0;
    }
    fn following(&mut self, offset: usize) -> Option<usize> {
        if let (Some(first), Some(last)) = (
            self.dictionary_breaks.first(),
            self.dictionary_breaks.last(),
        ) {
            if *first <= offset && offset < *last {
                self.dictionary_position = self.dictionary_breaks.partition_point(|p| *p <= offset);
                self.position = self.dictionary_breaks[self.dictionary_position];
                return Some(self.position);
            }
        }
        self.dictionary_breaks.clear();
        self.position = offset;
        if offset == 0 {
            self.cached = self.next_rule();
            return self.cached;
        }
        let mut result = match self.cached {
            Some(previous) if previous < offset => {
                self.position = previous;
                Some(previous)
            }
            _ => Some(self.previous_rule()),
        };
        while result.is_some_and(|value| value <= offset) {
            result = self.next_rule();
        }
        self.cached = result;
        result
    }
    pub fn is_boundary(&mut self, offset: usize) -> Option<bool> {
        if offset > self.input.len() {
            return None;
        }
        if offset == 0 {
            return Some(true);
        }
        Some(self.following(offset - 1) == Some(offset))
    }
    pub fn next(&mut self) -> Option<usize> {
        self.next_rule()
    }
}
