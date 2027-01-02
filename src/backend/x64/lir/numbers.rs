//! Maps and sets by the numbers of a function's registers, blocks or places: small ones, one after another. What a number
//! has is found by a look into a table that's as long as the largest of them, where a hash map works out a hash, looks,
//! compares, and is copied again and again as it grows. They have those of a hash
//! map's functions that are used here, and are gone through in the order things were put in them.

/// What each of some numbers has.
#[derive(Clone, Debug)]
pub(super) struct ByNumber<T> {
    /// for each number where it is in `all`, counted from 1 (0, or past the end: it isn't there)
    at: Vec<u32>,
    all: Vec<(usize, T)>,
}

impl<T> Default for ByNumber<T> {
    fn default() -> Self {
        ByNumber { at: Vec::new(), all: Vec::new() }
    }
}

impl<T> ByNumber<T> {
    #[inline]
    fn place(&self, n: usize) -> Option<usize> {
        self.at.get(n).and_then(|at| (*at as usize).checked_sub(1))
    }

    /// Where `n` is, `make` put there if it wasn't.
    #[inline]
    fn put(&mut self, n: usize, make: impl FnOnce() -> T) -> usize {
        if let Some(at) = self.place(n) {
            return at;
        }
        if self.at.len() <= n {
            self.at.resize((n + 1).next_multiple_of(64), 0);
        }
        self.all.push((n, make()));
        self.at[n] = self.all.len() as u32;
        self.all.len() - 1
    }

    #[inline]
    pub fn get(&self, n: &usize) -> Option<&T> {
        self.place(*n).map(|at| &self.all[at].1)
    }

    #[inline]
    pub fn get_mut(&mut self, n: &usize) -> Option<&mut T> {
        self.place(*n).map(|at| &mut self.all[at].1)
    }

    #[inline]
    pub fn contains_key(&self, n: &usize) -> bool {
        self.place(*n).is_some()
    }

    #[inline]
    pub fn insert(&mut self, n: usize, value: T) -> Option<T> {
        match self.place(n) {
            Some(at) => Some(std::mem::replace(&mut self.all[at].1, value)),
            None => {
                self.put(n, || value);
                None
            }
        }
    }

    pub fn remove(&mut self, n: &usize) -> Option<T> {
        let at = self.place(*n)?;
        self.at[*n] = 0;
        let (_, value) = self.all.swap_remove(at);
        if let Some((moved, _)) = self.all.get(at) {
            self.at[*moved] = at as u32 + 1;
        }
        Some(value)
    }

    pub fn entry(&mut self, n: usize) -> Entry<'_, T> {
        Entry { map: self, n }
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// (the table stays as long as it is, only what's in it is taken out)
    pub fn clear(&mut self) {
        self.all.iter().for_each(|(n, _)| self.at[*n] = 0);
        self.all.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = (&usize, &T)> + Clone {
        self.all.iter().map(|(n, value)| (n, value))
    }

    pub fn keys(&self) -> impl Iterator<Item = &usize> + Clone {
        self.all.iter().map(|(n, _)| n)
    }

    pub fn values(&self) -> impl Iterator<Item = &T> + Clone {
        self.all.iter().map(|(_, value)| value)
    }

    pub fn into_values(self) -> impl Iterator<Item = T> {
        self.all.into_iter().map(|(_, value)| value)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&usize, &mut T) -> bool) {
        let at = &mut self.at;
        let mut kept = 0;
        self.all.retain_mut(|(n, value)| {
            let stays = keep(n, value);
            kept += u32::from(stays);
            at[*n] = if stays { kept } else { 0 };
            stays
        });
    }
}

/// A number's place in a map, whether it's there or not.
pub(super) struct Entry<'m, T> {
    map: &'m mut ByNumber<T>,
    n: usize,
}

impl<'m, T> Entry<'m, T> {
    pub fn or_insert_with(self, make: impl FnOnce() -> T) -> &'m mut T {
        let at = self.map.put(self.n, make);
        &mut self.map.all[at].1
    }

    pub fn or_insert(self, value: T) -> &'m mut T {
        self.or_insert_with(|| value)
    }

    pub fn or_default(self) -> &'m mut T
    where
        T: Default,
    {
        self.or_insert_with(T::default)
    }

    pub fn and_modify(self, change: impl FnOnce(&mut T)) -> Self {
        if let Some(value) = self.map.get_mut(&self.n) {
            change(value);
        }
        self
    }
}

impl<T> std::ops::Index<&usize> for ByNumber<T> {
    type Output = T;
    fn index(&self, n: &usize) -> &T {
        self.get(n).expect("a number that's in the map")
    }
}

impl<T> Extend<(usize, T)> for ByNumber<T> {
    fn extend<I: IntoIterator<Item = (usize, T)>>(&mut self, more: I) {
        more.into_iter().for_each(|(n, value)| {
            self.insert(n, value);
        });
    }
}

impl<T> FromIterator<(usize, T)> for ByNumber<T> {
    fn from_iter<I: IntoIterator<Item = (usize, T)>>(all: I) -> Self {
        let mut map = ByNumber::default();
        map.extend(all);
        map
    }
}

impl<T> IntoIterator for ByNumber<T> {
    type Item = (usize, T);
    type IntoIter = std::vec::IntoIter<(usize, T)>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.into_iter()
    }
}

impl<'m, T> IntoIterator for &'m ByNumber<T> {
    type Item = (&'m usize, &'m T);
    type IntoIter = std::iter::Map<std::slice::Iter<'m, (usize, T)>, fn(&'m (usize, T)) -> (&'m usize, &'m T)>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter().map(|(n, value)| (n, value))
    }
}

/// Some numbers.
#[derive(Clone, Debug, Default)]
pub(super) struct NumberSet {
    bits: Vec<u64>,
    all: Vec<usize>,
}

impl NumberSet {
    #[inline]
    pub fn contains(&self, n: &usize) -> bool {
        self.bits.get(n / 64).is_some_and(|word| word >> (n % 64) & 1 == 1)
    }

    /// Put `n` in: whether it wasn't there.
    #[inline]
    pub fn insert(&mut self, n: usize) -> bool {
        if self.bits.len() <= n / 64 {
            self.bits.resize(n / 64 + 1, 0);
        }
        let (word, bit) = (&mut self.bits[n / 64], 1 << (n % 64));
        let new = *word & bit == 0;
        if new {
            *word |= bit;
            self.all.push(n);
        }
        new
    }

    pub fn remove(&mut self, n: &usize) -> bool {
        let there = self.contains(n);
        if there {
            self.bits[n / 64] &= !(1 << (n % 64));
            self.all.retain(|m| m != n);
        }
        there
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, usize> {
        self.all.iter()
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&usize) -> bool) {
        let bits = &mut self.bits;
        self.all.retain(|n| {
            let stays = keep(n);
            if !stays {
                bits[n / 64] &= !(1 << (n % 64));
            }
            stays
        });
    }

    pub fn is_subset(&self, other: &NumberSet) -> bool {
        self.all.iter().all(|n| other.contains(n))
    }
}

/// (the same numbers, whichever way they came)
impl PartialEq for NumberSet {
    fn eq(&self, other: &NumberSet) -> bool {
        self.len() == other.len() && self.is_subset(other)
    }
}

impl Eq for NumberSet {}

impl Extend<usize> for NumberSet {
    fn extend<I: IntoIterator<Item = usize>>(&mut self, more: I) {
        more.into_iter().for_each(|n| {
            self.insert(n);
        });
    }
}

impl<'n> Extend<&'n usize> for NumberSet {
    fn extend<I: IntoIterator<Item = &'n usize>>(&mut self, more: I) {
        self.extend(more.into_iter().copied());
    }
}

impl FromIterator<usize> for NumberSet {
    fn from_iter<I: IntoIterator<Item = usize>>(all: I) -> Self {
        let mut numbers = NumberSet::default();
        numbers.extend(all);
        numbers
    }
}

impl IntoIterator for NumberSet {
    type Item = usize;
    type IntoIter = std::vec::IntoIter<usize>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.into_iter()
    }
}

impl<'n> IntoIterator for &'n NumberSet {
    type Item = &'n usize;
    type IntoIter = std::slice::Iter<'n, usize>;
    fn into_iter(self) -> Self::IntoIter {
        self.all.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They have what a hash map and a hash set have after the same changes, and it's gone through as it came.
    #[test]
    fn they_hold_what_hash_maps_do() {
        let (mut map, mut set) = (ByNumber::<u64>::default(), NumberSet::default());
        let (mut known, mut known_set) = (std::collections::HashMap::<usize, u64>::new(), std::collections::HashSet::<usize>::new());
        let mut seed = 7u64;
        let mut next = |below: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % below
        };
        for round in 0..20_000u64 {
            let n = next(300) as usize;
            match next(7) {
                0 | 1 => assert_eq!(map.insert(n, round), known.insert(n, round)),
                2 => assert_eq!(map.remove(&n), known.remove(&n)),
                3 => assert_eq!(*map.entry(n).and_modify(|v| *v += 1).or_insert(5), *known.entry(n).and_modify(|v| *v += 1).or_insert(5)),
                4 => assert_eq!(set.insert(n), known_set.insert(n)),
                5 => assert_eq!(set.remove(&n), known_set.remove(&n)),
                _ if round % 50 == 0 => {
                    map.retain(|n, v| (*n as u64 + *v) % 3 != 0);
                    known.retain(|n, v| (*n as u64 + *v) % 3 != 0);
                    set.retain(|n| n % 5 != 0);
                    known_set.retain(|n| n % 5 != 0);
                }
                _ => {}
            }
            assert!(map.get(&n) == known.get(&n) && set.contains(&n) == known_set.contains(&n) && map.len() == known.len() && set.len() == known_set.len());
        }
        assert!(map.iter().all(|(n, v)| known[n] == *v) && set.iter().all(|n| known_set.contains(n)));
        assert_eq!([9, 700, 2].into_iter().map(|n| (n, n + 1)).collect::<ByNumber<usize>>().into_iter().collect::<Vec<_>>(), [(9, 10), (700, 701), (2, 3)]);
        assert!(NumberSet::from_iter([1, 65]) == NumberSet::from_iter([65, 1, 1]) && NumberSet::from_iter([1]) != NumberSet::from_iter([65]));
        assert!(map.get(&100_000).is_none() && !set.contains(&100_000));
    }
}
