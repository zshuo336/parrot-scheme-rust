use crate::{Cancellation, Error, Result, name_table::NameTable, syntax::identifier_text};
use alloc::string::String;
use triomphe::Arc;

/// Published interactions and staged syntax scopes share a table until a name changes.
#[derive(Clone, Default)]
pub(super) struct SharedNames<V>(Option<Arc<NameTable<V>>>);

impl<V: Copy + PartialEq> SharedNames<V> {
    pub(super) fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |table| table.len())
    }

    pub(super) fn get(&self, name: &str) -> Option<&V> {
        self.0.as_ref()?.get(name)
    }

    pub(super) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, &V)> {
        self.0.iter().flat_map(|table| table.iter())
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &String> {
        self.iter().map(|(name, _)| name)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }

    pub(super) fn set(&mut self, name: &str, value: V, cancel: &Cancellation) -> Result<()> {
        cancel.check()?;
        if self.get(name) == Some(&value) {
            return Ok(());
        }
        const STORAGE: &str = "Cannot grow interaction name table";
        if let Some(table) = self.0.as_mut().and_then(Arc::get_mut) {
            if let Some(old) = table.get_mut(name) {
                *old = value;
            } else {
                table.try_set(identifier_text(name)?, value, STORAGE)?;
            }
            return Ok(());
        }
        let mut table = match &self.0 {
            Some(shared) => shared.try_copy_with(STORAGE, |key, slot| {
                cancel.check()?;
                Ok((identifier_text(key)?, *slot))
            })?,
            None => NameTable::new(),
        };
        table.try_set(identifier_text(name)?, value, STORAGE)?;
        self.0 = Some(
            Arc::try_new(table)
                .map_err(|_| Error::allocation_failed("Cannot share interaction name table"))?,
        );
        Ok(())
    }
}
