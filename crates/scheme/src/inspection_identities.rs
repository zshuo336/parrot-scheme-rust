use alloc::string::String;
use hashbrown::{HashTable, TryReserveError};

struct Entry {
    hash: u64,
    key: String,
    id: usize,
}

#[derive(Default)]
pub(super) struct Identities {
    entries: HashTable<Entry>,
}

impl Identities {
    pub(super) fn find(&self, hash: u64, key: &str) -> Option<usize> {
        self.entries.find(hash, |e| e.key == key).map(|e| e.id)
    }

    pub(super) fn reserve_one(&mut self) -> Result<(), TryReserveError> {
        self.entries.try_reserve(1, |e| e.hash)
    }

    // Called after reserve_one succeeds and the resource charge is committed.
    pub(super) fn insert_reserved(&mut self, hash: u64, key: String) -> usize {
        let id = self.entries.len() + 1;
        self.entries
            .insert_unique(hash, Entry { hash, key, id }, |e| e.hash);
        id
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }
}
