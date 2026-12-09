// Word storage for the native java.util.BitSet provider. Allocation identity
// and Java exception projection belong to the owning reference.
#[derive(Clone, Debug)]
struct BitSetWords {
    words: Vec<u64>,
    words_in_use: usize,
    size_is_sticky: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BitSetBounds {
    NegativeCapacity(i32),
    BitIndex(i32),
    FromIndex(i32),
    ToIndex(i32),
    ReversedRange(i32, i32),
    PreviousFromIndex(i32),
}

#[derive(Clone, Copy)]
enum BitSetRangeOperation {
    Set,
    Clear,
    Flip,
}

#[derive(Clone, Copy)]
enum BitSetLogicalOperation {
    And,
    AndNot,
    Or,
    Xor,
}

impl BitSetWords {
    fn default_capacity() -> Self {
        Self::with_capacity(64, false)
    }

    fn capacity(bits: i32) -> Result<Self, BitSetBounds> {
        if bits < 0 {
            return Err(BitSetBounds::NegativeCapacity(bits));
        }
        Ok(Self::with_capacity(bits as usize, true))
    }

    fn with_capacity(bits: usize, size_is_sticky: bool) -> Self {
        Self {
            words: vec![0; bits.div_ceil(64)],
            words_in_use: 0,
            size_is_sticky,
        }
    }

    fn grow(&mut self, words: usize) {
        if words > self.words.len() {
            self.words.resize(words.max(self.words.len() * 2), 0);
            self.size_is_sticky = false;
        }
    }

    fn update_words_in_use(&mut self) {
        self.words_in_use = self
            .in_use()
            .iter()
            .rposition(|word| *word != 0)
            .map_or(0, |last| last + 1);
    }

    fn in_use(&self) -> &[u64] {
        &self.words[..self.words_in_use]
    }

    fn size(&self) -> i32 {
        (self.words.len() * 64) as i32
    }

    fn length(&self) -> i32 {
        self.in_use().last().map_or(0, |last| {
            ((self.words_in_use - 1) * 64 + (64 - last.leading_zeros()) as usize) as i32
        })
    }

    fn stream_fence(&self) -> i32 {
        if self.words_in_use >= (i32::MAX as usize) / 64 {
            i32::MAX
        } else {
            (self.words_in_use * 64) as i32
        }
    }

    fn cardinality(&self) -> i32 {
        self.in_use().iter().fold(0i32, |count, word| {
            count.wrapping_add(word.count_ones() as i32)
        })
    }

    fn is_empty(&self) -> bool {
        self.words_in_use == 0
    }

    fn clear_all(&mut self) {
        self.words[..self.words_in_use].fill(0);
        self.words_in_use = 0;
    }

    fn get(&self, index: i32) -> Result<bool, BitSetBounds> {
        let bit = usize::try_from(index).map_err(|_| BitSetBounds::BitIndex(index))?;
        Ok(self
            .in_use()
            .get(bit / 64)
            .is_some_and(|word| word & (1 << (bit % 64)) != 0))
    }

    fn change_bit(
        &mut self,
        index: i32,
        operation: BitSetRangeOperation,
    ) -> Result<(), BitSetBounds> {
        let bit = usize::try_from(index).map_err(|_| BitSetBounds::BitIndex(index))?;
        self.change_span(bit, bit + 1, operation);
        Ok(())
    }

    fn change_range(
        &mut self,
        from: i32,
        to: i32,
        operation: BitSetRangeOperation,
    ) -> Result<(), BitSetBounds> {
        let (from, to) = Self::check_range(from, to)?;
        self.change_span(from, to, operation);
        Ok(())
    }

    fn check_range(from: i32, to: i32) -> Result<(usize, usize), BitSetBounds> {
        let start = usize::try_from(from).map_err(|_| BitSetBounds::FromIndex(from))?;
        let end = usize::try_from(to).map_err(|_| BitSetBounds::ToIndex(to))?;
        if start > end {
            return Err(BitSetBounds::ReversedRange(from, to));
        }
        Ok((start, end))
    }

    fn change_span(&mut self, from: usize, to: usize, operation: BitSetRangeOperation) {
        let to = match operation {
            BitSetRangeOperation::Clear => to.min(self.words_in_use * 64),
            _ => to,
        };
        if from >= to {
            return;
        }
        let first = from / 64;
        let last = (to - 1) / 64;
        self.grow(last + 1);
        self.words_in_use = self.words_in_use.max(last + 1);
        let first_mask = u64::MAX << (from % 64);
        let last_mask = u64::MAX >> (63 - ((to - 1) % 64));
        for (index, word) in self.words[first..=last].iter_mut().enumerate() {
            let from_mask = if index == 0 { first_mask } else { u64::MAX };
            let to_mask = if first + index == last {
                last_mask
            } else {
                u64::MAX
            };
            let mask = from_mask & to_mask;
            match operation {
                BitSetRangeOperation::Set => *word |= mask,
                BitSetRangeOperation::Clear => *word &= !mask,
                BitSetRangeOperation::Flip => *word ^= mask,
            };
        }
        self.update_words_in_use();
    }

    fn copy_range(&self, from: i32, to: i32) -> Result<Self, BitSetBounds> {
        let (from, to) = Self::check_range(from, to)?;
        let to = to.min(self.length().max(0) as usize);
        let bits = to.saturating_sub(from);
        let mut copy = Self::with_capacity(bits, true);
        let first = from / 64;
        let shift = from % 64;
        for (index, word) in copy.words.iter_mut().enumerate() {
            let source = index + first;
            let low = self.words[source] >> shift;
            let high = if shift == 0 {
                0
            } else {
                self.in_use().get(source + 1).copied().unwrap_or(0) << (64 - shift)
            };
            *word = low | high;
        }
        if bits % 64 != 0 {
            *copy.words.last_mut().expect("non-empty range") &= u64::MAX >> (64 - (bits % 64));
        }
        copy.words_in_use = copy.words.len();
        copy.update_words_in_use();
        Ok(copy)
    }

    fn clone_java(&mut self) -> Self {
        if !self.size_is_sticky {
            self.words.truncate(self.words_in_use);
        }
        self.clone()
    }

    fn content_equals(&self, other: &Self) -> bool {
        self.in_use() == other.in_use()
    }

    fn intersects(&self, other: &Self) -> bool {
        self.in_use()
            .iter()
            .zip(other.in_use())
            .any(|(left, right)| left & right != 0)
    }

    fn combine(&mut self, other: &Self, operation: BitSetLogicalOperation) {
        if matches!(
            operation,
            BitSetLogicalOperation::Or | BitSetLogicalOperation::Xor
        ) {
            self.grow(other.words_in_use);
            self.words_in_use = self.words_in_use.max(other.words_in_use);
        }
        for (index, left) in self.words[..self.words_in_use].iter_mut().enumerate() {
            let right = other.in_use().get(index).copied().unwrap_or(0);
            match operation {
                BitSetLogicalOperation::And => *left &= right,
                BitSetLogicalOperation::AndNot => *left &= !right,
                BitSetLogicalOperation::Or => *left |= right,
                BitSetLogicalOperation::Xor => *left ^= right,
            }
        }
        self.update_words_in_use();
    }

    fn next(&self, from: i32, set: bool) -> Result<i32, BitSetBounds> {
        let from = usize::try_from(from).map_err(|_| BitSetBounds::FromIndex(from))?;
        let first = from / 64;
        if first >= self.words_in_use {
            return Ok(if set { -1 } else { from as i32 });
        }
        for (index, word) in self.in_use().iter().enumerate().skip(first) {
            let mask = if index == first {
                u64::MAX << (from % 64)
            } else {
                u64::MAX
            };
            let eligible = (if set { *word } else { !word }) & mask;
            if eligible != 0 {
                return Ok((index * 64 + eligible.trailing_zeros() as usize) as i32);
            }
        }
        Ok(if set {
            -1
        } else {
            (self.words_in_use * 64) as i32
        })
    }

    fn previous(&self, from: i32, set: bool) -> Result<i32, BitSetBounds> {
        if from == -1 {
            return Ok(-1);
        }
        let from = usize::try_from(from).map_err(|_| BitSetBounds::PreviousFromIndex(from))?;
        let first = from / 64;
        if first >= self.words_in_use && !set {
            return Ok(from as i32);
        }
        let end = first.min(self.words_in_use.saturating_sub(1));
        for (index, word) in self.in_use().iter().enumerate().take(end + 1).rev() {
            let mask = if index == first {
                u64::MAX >> (63 - from % 64)
            } else {
                u64::MAX
            };
            let eligible = (if set { *word } else { !word }) & mask;
            if eligible != 0 {
                return Ok((index * 64 + (63 - eligible.leading_zeros()) as usize) as i32);
            }
        }
        Ok(-1)
    }

    fn hash_code(&self) -> i32 {
        let hash = self
            .in_use()
            .iter()
            .enumerate()
            .fold(1234u64, |hash, (index, word)| {
                hash ^ word.wrapping_mul(index as u64 + 1)
            });
        (hash ^ (hash >> 32)) as i32
    }

    fn to_long_array(&self) -> Vec<i64> {
        self.in_use().iter().map(|word| *word as i64).collect()
    }

    fn to_byte_array(&self) -> Vec<i8> {
        let byte_count = self.in_use().last().map_or(0, |last| {
            (self.words_in_use - 1) * 8 + ((64 - last.leading_zeros()) as usize).div_ceil(8)
        });
        self.in_use()
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .take(byte_count)
            .map(|byte| byte as i8)
            .collect()
    }
}
