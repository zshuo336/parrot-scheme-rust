use super::Binding;
use crate::{Result, name_table::NameTable};
use alloc::string::String;
use core::ops::Index;

pub(crate) type Imports = NameTable<Binding>;
const STORAGE: &str = "Cannot grow import binding table";
impl Imports {
    pub fn try_insert(&mut self, key: String, binding: Binding) -> Result<Option<Binding>> {
        self.try_set(key, binding, STORAGE)
    }
    pub fn try_copy(&self, cancellation: &crate::Cancellation) -> Result<Self> {
        self.try_copy_with(STORAGE, |name, binding| {
            cancellation.check()?;
            Ok((crate::syntax::identifier_text(name)?, binding.try_copy()?))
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
}
impl Index<&str> for Imports {
    type Output = Binding;
    fn index(&self, key: &str) -> &Binding {
        self.get(key).expect("existing import")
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
        imports.assert_valid_pages();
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
