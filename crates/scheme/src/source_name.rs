use alloc::{borrow::Cow, boxed::Box, string::String, sync::Arc};
use core::{borrow::Borrow, fmt, ops::Deref};

/// 不可变来源名称；语法位置和诊断复制共享内容，不重复申请名称存储。
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SourceName(Arc<str>);

impl SourceName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Deref for SourceName {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl AsRef<str> for SourceName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
impl Borrow<str> for SourceName {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}
impl fmt::Display for SourceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), formatter)
    }
}
impl fmt::Debug for SourceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), formatter)
    }
}
impl From<String> for SourceName {
    fn from(value: String) -> Self {
        Self(Arc::from(value))
    }
}
impl From<&str> for SourceName {
    fn from(value: &str) -> Self {
        Self(Arc::from(value))
    }
}
impl From<&String> for SourceName {
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}
impl From<Arc<str>> for SourceName {
    fn from(value: Arc<str>) -> Self {
        Self(value)
    }
}
impl From<Box<str>> for SourceName {
    fn from(value: Box<str>) -> Self {
        Self(Arc::from(value))
    }
}
impl From<Cow<'_, str>> for SourceName {
    fn from(value: Cow<'_, str>) -> Self {
        Self::from(value.into_owned())
    }
}
impl From<&SourceName> for SourceName {
    fn from(value: &SourceName) -> Self {
        value.clone()
    }
}
impl From<SourceName> for String {
    fn from(value: SourceName) -> Self {
        String::from(value.as_str())
    }
}
impl From<&SourceName> for String {
    fn from(value: &SourceName) -> Self {
        String::from(value.as_str())
    }
}
impl PartialEq<str> for SourceName {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}
impl PartialEq<&str> for SourceName {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
impl PartialEq<String> for SourceName {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}
impl PartialEq<SourceName> for String {
    fn eq(&self, other: &SourceName) -> bool {
        self.as_str() == other.as_str()
    }
}
impl PartialEq<SourceName> for str {
    fn eq(&self, other: &SourceName) -> bool {
        self == other.as_str()
    }
}
impl PartialEq<SourceName> for &str {
    fn eq(&self, other: &SourceName) -> bool {
        *self == other.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{collections::BTreeMap, format};

    #[test]
    fn clones_share_immutable_storage_and_keep_text_traits() {
        let name = SourceName::from("source.ss");
        let copied = name.clone();
        assert!(Arc::ptr_eq(&name.0, &copied.0));
        assert_eq!(name, "source.ss");
        assert_eq!(name, String::from("source.ss"));
        assert_eq!(format!("{name}"), "source.ss");
        assert_eq!(format!("{name:?}"), "\"source.ss\"");
        assert_eq!(BTreeMap::from([(copied, 42)]).get("source.ss"), Some(&42));
        assert_eq!(String::from(name), "source.ss");
    }
}
