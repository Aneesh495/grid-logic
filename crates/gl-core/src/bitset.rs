//! Compact bitset representation of candidate symbol sets supporting 1..=256 symbols.
//!
//! Uses a single inline `u64` with zero heap allocation for grids up to 64x64,
//! and falls back cleanly to a multi-word heap vector if a custom higher-size
//! profile exceeds 64 symbols.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Candidate symbol bitset (`1..=max_symbol`).
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CandidateSet {
    max_symbol: u16,
    inline: u64,
    extra: Vec<u64>,
}

impl CandidateSet {
    /// Creates an empty candidate set for alphabet `1..=max_symbol`.
    pub fn empty(max_symbol: usize) -> Self {
        let extra_words = if max_symbol > 64 {
            (max_symbol - 64).div_ceil(64)
        } else {
            0
        };
        Self {
            max_symbol: max_symbol as u16,
            inline: 0,
            extra: vec![0; extra_words],
        }
    }

    /// Creates a full candidate set containing all symbols `1..=max_symbol`.
    pub fn full(max_symbol: usize) -> Self {
        let mut set = Self::empty(max_symbol);
        if max_symbol == 0 {
            return set;
        }
        if max_symbol <= 64 {
            set.inline = if max_symbol == 64 {
                u64::MAX
            } else {
                (1u64 << max_symbol) - 1
            };
        } else {
            set.inline = u64::MAX;
            let rem = max_symbol - 64;
            let full_words = rem / 64;
            let tail_bits = rem % 64;
            for w in set.extra.iter_mut().take(full_words) {
                *w = u64::MAX;
            }
            if tail_bits > 0 {
                set.extra[full_words] = (1u64 << tail_bits) - 1;
            }
        }
        set
    }

    /// Creates a singleton candidate set containing only `symbol` (`1..=max_symbol`).
    pub fn singleton(max_symbol: usize, symbol: u16) -> Self {
        let mut set = Self::empty(max_symbol);
        set.insert(symbol);
        set
    }

    /// Alphabet upper bound (`N`).
    #[inline]
    pub const fn max_symbol(&self) -> usize {
        self.max_symbol as usize
    }

    /// Returns `true` if `symbol` (`1..=max_symbol`) is present.
    #[inline]
    pub fn contains(&self, symbol: u16) -> bool {
        if symbol == 0 || symbol > self.max_symbol {
            return false;
        }
        let bit = (symbol - 1) as usize;
        if bit < 64 {
            (self.inline & (1u64 << bit)) != 0
        } else {
            let word = (bit - 64) / 64;
            let offset = (bit - 64) % 64;
            (self.extra[word] & (1u64 << offset)) != 0
        }
    }

    /// Inserts `symbol`, returning `true` if it was newly added.
    #[inline]
    pub fn insert(&mut self, symbol: u16) -> bool {
        if symbol == 0 || symbol > self.max_symbol {
            return false;
        }
        let bit = (symbol - 1) as usize;
        if bit < 64 {
            let mask = 1u64 << bit;
            let was = (self.inline & mask) != 0;
            self.inline |= mask;
            !was
        } else {
            let word = (bit - 64) / 64;
            let offset = (bit - 64) % 64;
            let mask = 1u64 << offset;
            let was = (self.extra[word] & mask) != 0;
            self.extra[word] |= mask;
            !was
        }
    }

    /// Removes `symbol`, returning `true` if it was present.
    #[inline]
    pub fn remove(&mut self, symbol: u16) -> bool {
        if symbol == 0 || symbol > self.max_symbol {
            return false;
        }
        let bit = (symbol - 1) as usize;
        if bit < 64 {
            let mask = 1u64 << bit;
            let was = (self.inline & mask) != 0;
            self.inline &= !mask;
            was
        } else {
            let word = (bit - 64) / 64;
            let offset = (bit - 64) % 64;
            let mask = 1u64 << offset;
            let was = (self.extra[word] & mask) != 0;
            self.extra[word] &= !mask;
            was
        }
    }

    /// Number of symbols currently in the set.
    #[inline]
    pub fn len(&self) -> usize {
        let mut count = self.inline.count_ones() as usize;
        for &w in &self.extra {
            count += w.count_ones() as usize;
        }
        count
    }

    /// Returns `true` if the set contains no symbols.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inline == 0 && self.extra.iter().all(|&w| w == 0)
    }

    /// Returns the sole symbol if `self.len() == 1`, otherwise `None`.
    #[inline]
    pub fn as_singleton(&self) -> Option<u16> {
        if self.len() == 1 {
            self.first()
        } else {
            None
        }
    }

    /// Lowest symbol in the set, if non-empty.
    #[inline]
    pub fn first(&self) -> Option<u16> {
        if self.inline != 0 {
            return Some(self.inline.trailing_zeros() as u16 + 1);
        }
        for (idx, &w) in self.extra.iter().enumerate() {
            if w != 0 {
                return Some((64 + idx * 64 + w.trailing_zeros() as usize + 1) as u16);
            }
        }
        None
    }

    /// Highest symbol in the set, if non-empty.
    #[inline]
    pub fn last(&self) -> Option<u16> {
        for (idx, &w) in self.extra.iter().enumerate().rev() {
            if w != 0 {
                let bit = 63 - w.leading_zeros() as usize;
                return Some((64 + idx * 64 + bit + 1) as u16);
            }
        }
        if self.inline != 0 {
            let bit = 63 - self.inline.leading_zeros() as usize;
            return Some((bit + 1) as u16);
        }
        None
    }

    /// Returns the inline `u64` mask directly (valid when `max_symbol <= 64`).
    #[inline]
    pub const fn raw_u64(&self) -> u64 {
        self.inline
    }

    /// Sets the inline `u64` mask directly (masked to `1..=max_symbol`).
    #[inline]
    pub fn set_raw_u64(&mut self, mask: u64) {
        let cap = if self.max_symbol >= 64 {
            u64::MAX
        } else {
            (1u64 << self.max_symbol) - 1
        };
        self.inline = mask & cap;
        for w in &mut self.extra {
            *w = 0;
        }
    }

    /// In-place intersection (`self &= other`). Missing words are empty.
    /// Returns `true` if `self` changed.
    pub fn intersect_with(&mut self, other: &Self) -> bool {
        let mut changed = false;
        let next = self.inline & other.inline;
        if next != self.inline {
            self.inline = next;
            changed = true;
        }
        for (index, a) in self.extra.iter_mut().enumerate() {
            let nw = *a & other.extra.get(index).copied().unwrap_or(0);
            if nw != *a {
                *a = nw;
                changed = true;
            }
        }
        changed
    }

    /// In-place union (`self |= other`), clipped to the receiving alphabet.
    /// Returns `true` if `self` changed.
    pub fn union_with(&mut self, other: &Self) -> bool {
        let mut changed = false;
        let inline_cap = if self.max_symbol >= 64 { u64::MAX } else { (1u64 << self.max_symbol) - 1 };
        let next = self.inline | (other.inline & inline_cap);
        if next != self.inline {
            self.inline = next;
            changed = true;
        }
        for (index, (a, b)) in self.extra.iter_mut().zip(other.extra.iter()).enumerate() {
            let remaining = self.max_symbol as usize - 64 * (index + 1);
            let cap = if remaining >= 64 { u64::MAX } else { (1u64 << remaining) - 1 };
            let nw = *a | (*b & cap);
            if nw != *a {
                *a = nw;
                changed = true;
            }
        }
        changed
    }

    /// In-place set difference (`self &= !other`). Returns `true` if `self` changed.
    pub fn remove_all(&mut self, other: &Self) -> bool {
        let mut changed = false;
        let next = self.inline & !other.inline;
        if next != self.inline {
            self.inline = next;
            changed = true;
        }
        for (a, b) in self.extra.iter_mut().zip(other.extra.iter()) {
            let nw = *a & !*b;
            if nw != *a {
                *a = nw;
                changed = true;
            }
        }
        changed
    }

    /// Returns `true` if `self` is a subset of `other`.
    pub fn is_subset_of(&self, other: &Self) -> bool {
        if (self.inline & !other.inline) != 0 {
            return false;
        }
        self.extra
            .iter()
            .enumerate()
            .all(|(index, a)| (*a & !other.extra.get(index).copied().unwrap_or(0)) == 0)
    }

    /// Returns `true` if `self` and `other` share at least one symbol.
    pub fn intersects(&self, other: &Self) -> bool {
        if (self.inline & other.inline) != 0 {
            return true;
        }
        self.extra
            .iter()
            .zip(other.extra.iter())
            .any(|(a, b)| (*a & *b) != 0)
    }

    /// Collects all symbols in ascending order.
    pub fn to_vec(&self) -> Vec<u16> {
        self.iter().collect()
    }

    /// Iterates over all symbols in ascending order.
    pub fn iter(&self) -> CandidateIter<'_> {
        CandidateIter {
            curr: self.inline,
            extra: &self.extra,
            word_idx: 0,
        }
    }
}

/// Iterator over set bits in a [`CandidateSet`].
pub struct CandidateIter<'a> {
    curr: u64,
    extra: &'a [u64],
    word_idx: usize,
}

impl<'a> Iterator for CandidateIter<'a> {
    type Item = u16;

    fn next(&mut self) -> Option<Self::Item> {
        while self.curr == 0 {
            if self.word_idx >= self.extra.len() {
                return None;
            }
            self.curr = self.extra[self.word_idx];
            self.word_idx += 1;
        }
        let tz = self.curr.trailing_zeros() as usize;
        self.curr &= self.curr - 1;
        let base = if self.word_idx == 0 {
            0
        } else {
            self.word_idx * 64
        };
        Some((base + tz + 1) as u16)
    }
}

impl fmt::Debug for CandidateSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_vec())
    }
}
