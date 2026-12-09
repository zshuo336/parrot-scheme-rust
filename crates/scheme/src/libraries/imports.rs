use super::Binding;
use crate::{Error, Result};
use alloc::{
    string::String,
    vec::{IntoIter, Vec},
};
use core::{iter::Flatten, ops::Index};

type Entry = (String, Binding);
// Bound how many bindings one insertion can move. Each page stays sorted,
// and the last key in one page is less than the first key in the next.
const PAGE_SIZE: usize = 32;

#[derive(Clone, Debug, Default)]
pub(crate) struct Imports {
    pages: Vec<Vec<Entry>>,
    len: usize,
}

fn storage_error<T>(_: T) -> Error {
    Error::allocation_failed("Cannot grow import binding table")
}

impl Imports {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn page(&self, key: &str) -> usize {
        self.pages
            .partition_point(|p| p.last().unwrap().0.as_str() < key)
    }

    pub fn get(&self, key: &str) -> Option<&Binding> {
        let page = self.pages.get(self.page(key))?;
        let i = page.binary_search_by(|e| e.0.as_str().cmp(key)).ok()?;
        Some(&page[i].1)
    }
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Binding> {
        let idx = self.page(key);
        let page = self.pages.get_mut(idx)?;
        let i = page.binary_search_by(|e| e.0.as_str().cmp(key)).ok()?;
        Some(&mut page[i].1)
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn try_insert(&mut self, key: String, binding: Binding) -> Result<Option<Binding>> {
        if self
            .pages
            .last()
            .is_none_or(|last| last.last().unwrap().0 < key)
        {
            if let Some(page) = self.pages.last_mut().filter(|page| page.len() < PAGE_SIZE) {
                page.try_reserve(1).map_err(storage_error)?;
                page.push((key, binding));
            } else {
                let mut page = Vec::new();
                let capacity = if self.pages.is_empty() { 4 } else { PAGE_SIZE };
                page.try_reserve_exact(capacity).map_err(storage_error)?;
                self.pages.try_reserve(1).map_err(storage_error)?;
                page.push((key, binding));
                self.pages.push(page);
            }
            self.len += 1;
            return Ok(None);
        }
        let mut index = self.page(&key);
        let mut slot = match self.pages[index].binary_search_by(|e| e.0.cmp(&key)) {
            Ok(i) => {
                return Ok(Some(core::mem::replace(
                    &mut self.pages[index][i].1,
                    binding,
                )));
            }
            Err(i) => i,
        };
        if self.pages[index].len() == PAGE_SIZE {
            // Reserve both containers before changing the published directory.
            let split = PAGE_SIZE / 2;
            let mut right = Vec::new();
            right
                .try_reserve(PAGE_SIZE - split + 1)
                .map_err(storage_error)?;
            self.pages.try_reserve(1).map_err(storage_error)?;
            right.extend(self.pages[index].drain(split..));
            self.pages.insert(index + 1, right);
            if slot >= split {
                index += 1;
                slot -= split;
            }
        } else {
            self.pages[index].try_reserve(1).map_err(storage_error)?;
        }
        self.pages[index].insert(slot, (key, binding));
        self.len += 1;
        Ok(None)
    }
    pub fn try_copy(&self, cancellation: &crate::Cancellation) -> Result<Self> {
        let mut pages = Vec::new();
        pages
            .try_reserve_exact(self.pages.len())
            .map_err(storage_error)?;
        for original in &self.pages {
            let mut page = Vec::new();
            page.try_reserve_exact(original.len())
                .map_err(storage_error)?;
            for (name, binding) in original {
                cancellation.check()?;
                page.push((crate::syntax::identifier_text(name)?, binding.try_copy()?));
            }
            pages.push(page);
        }
        Ok(Self {
            pages,
            len: self.len,
        })
    }
    pub fn try_extend(&mut self, other: Self) -> Result<()> {
        if self.is_empty() {
            *self = other;
            return Ok(());
        }
        for (name, binding) in other {
            self.try_insert(name, binding)?;
        }
        Ok(())
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Binding)> {
        self.pages.iter().flatten().map(|(k, v)| (k, v))
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.iter().map(|(k, _)| k)
    }
    pub fn values(&self) -> impl Iterator<Item = &Binding> {
        self.iter().map(|(_, v)| v)
    }
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Binding> {
        self.pages.iter_mut().flatten().map(|(_, v)| v)
    }
    pub fn retain(&mut self, mut keep: impl FnMut(&String, &Binding) -> bool) {
        for page in &mut self.pages {
            let before = page.len();
            page.retain(|(name, binding)| keep(name, binding));
            self.len -= before - page.len();
        }
        self.pages.retain(|p| !p.is_empty());
    }
}

impl Index<&str> for Imports {
    type Output = Binding;
    fn index(&self, key: &str) -> &Binding {
        self.get(key).expect("existing import")
    }
}
impl IntoIterator for Imports {
    type Item = Entry;
    type IntoIter = Flatten<IntoIter<Vec<Entry>>>;
    fn into_iter(self) -> Self::IntoIter {
        self.pages.into_iter().flatten()
    }
}
#[cfg(test)]
impl FromIterator<Entry> for Imports {
    fn from_iter<I: IntoIterator<Item = Entry>>(iter: I) -> Self {
        let mut out = Self::new();
        for (key, binding) in iter {
            out.try_insert(key, binding).unwrap();
        }
        out
    }
}
#[cfg(test)]
impl<const N: usize> From<[Entry; N]> for Imports {
    fn from(entries: [Entry; N]) -> Self {
        entries.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::libraries::Phases;
    use alloc::{collections::BTreeMap, format};

    fn check_against_reference(imports: &Imports, expected: &BTreeMap<String, Binding>) {
        assert_eq!(imports.len(), expected.len());
        assert!(imports.iter().eq(expected.iter()));
        for (key, value) in expected {
            assert_eq!(imports.get(key), Some(value));
        }
        assert!(
            imports
                .pages
                .iter()
                .all(|page| !page.is_empty() && page.len() <= PAGE_SIZE)
        );
    }

    #[test]
    fn imports_preserve_order_and_uniqueness_across_splits_and_filtering() {
        for stride in [1, 1086, 509] {
            let mut imports = Imports::new();
            let mut expected = BTreeMap::new();
            for i in 0..1087 {
                let key = format!("符{:04}", (i * stride) % 1087);
                let binding = Binding {
                    canonical: format!("value-{i}"),
                    syntax: i % 2 == 0,
                    phases: Phases::Run,
                };
                assert_eq!(
                    imports.try_insert(key.clone(), binding.clone()).unwrap(),
                    expected.insert(key, binding)
                );
            }
            check_against_reference(&imports, &expected);
            imports.retain(|key, _| key.ends_with('1'));
            expected.retain(|key, _| key.ends_with('1'));
            check_against_reference(&imports, &expected);
            for i in 0..1087 {
                let key = format!("符{i:04}");
                let binding = Binding {
                    canonical: format!("replacement-{i}"),
                    syntax: false,
                    phases: Phases::Expand,
                };
                assert_eq!(
                    imports.try_insert(key.clone(), binding.clone()).unwrap(),
                    expected.insert(key, binding)
                );
            }
            check_against_reference(&imports, &expected);
            assert!(imports.into_iter().eq(expected));
        }
    }
}
