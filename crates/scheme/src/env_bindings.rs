use crate::{Error, Result, heap::Value};
use alloc::{boxed::Box, string::String};
use core::{borrow::Borrow, cmp::Ordering, ops::Index};

// Each new key has exactly one fallible node allocation. Publishing a prepared
// node and rebalancing its AVL search path require no further allocations.
type Link<K = String, V = Option<Value>> = Option<Box<Node<K, V>>>;

#[derive(Clone, Debug)]
pub(crate) struct Node<K = String, V = Option<Value>> {
    name: K,
    value: V,
    children: [Link<K, V>; 2],
    height: u8,
}

// The managed-heap charge includes 32 bytes per name for node bookkeeping.
const _: () = assert!(size_of::<Node>() <= size_of::<(String, Option<Value>)>() + 32);

impl<K, V> Node<K, V> {
    pub(crate) fn new(name: K, value: V) -> Result<Box<Self>> {
        <Box<_> as fallible_collections::FallibleBox<_>>::try_new(Self {
            name,
            value,
            children: [None, None],
            height: 1,
        })
        .map_err(|_| Error::allocation_failed("Cannot allocate binding node"))
    }

    fn balance(&self) -> i16 {
        i16::from(height(&self.children[1])) - i16::from(height(&self.children[0]))
    }

    fn update_height(&mut self) {
        self.height = 1 + height(&self.children[0]).max(height(&self.children[1]));
    }
}

fn height<K, V>(link: &Link<K, V>) -> u8 {
    link.as_ref().map_or(0, |node| node.height)
}

// Promote the child on the heavy side, preserving the order of all keys.
fn rotate<K, V>(link: &mut Link<K, V>, side: usize) {
    let mut root = link.take().unwrap();
    let mut pivot = root.children[side].take().unwrap();
    root.children[side] = pivot.children[1 - side].take();
    root.update_height();
    pivot.children[1 - side] = Some(root);
    pivot.update_height();
    *link = Some(pivot);
}

fn publish<K: Ord, V>(link: &mut Link<K, V>, entry: Box<Node<K, V>>) {
    let Some(node) = link else {
        *link = Some(entry);
        return;
    };
    let side = match entry.name.cmp(&node.name) {
        Ordering::Less => 0,
        Ordering::Greater => 1,
        Ordering::Equal => {
            node.value = entry.value;
            return;
        }
    };
    publish(&mut node.children[side], entry);
    node.update_height();
    let balance = node.balance();
    if balance.abs() > 1 {
        let heavy = usize::from(balance > 0);
        let child = &mut node.children[heavy];
        if child.as_ref().unwrap().balance() * balance < 0 {
            rotate(child, 1 - heavy);
        }
        rotate(link, heavy);
    }
}

#[derive(Clone, Debug)]
pub(crate) struct OrderedBindings<K, V>(Link<K, V>);

pub(crate) type EnvBindings = OrderedBindings<String, Option<Value>>;

impl<K, V> Default for OrderedBindings<K, V> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: Ord, V, Q: Ord + ?Sized> Index<&Q> for OrderedBindings<K, V>
where
    K: Borrow<Q>,
{
    type Output = V;
    fn index(&self, key: &Q) -> &V {
        self.get(key).expect("existing binding")
    }
}

impl<K: Ord, V> OrderedBindings<K, V> {
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub fn get<Q: Ord + ?Sized>(&self, name: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        let mut next = self.0.as_deref();
        while let Some(node) = next {
            match name.cmp(node.name.borrow()) {
                Ordering::Equal => return Some(&node.value),
                order => next = node.children[usize::from(order.is_gt())].as_deref(),
            }
        }
        None
    }

    pub fn get_mut<Q: Ord + ?Sized>(&mut self, name: &Q) -> Option<&mut V>
    where
        K: Borrow<Q>,
    {
        let mut next = self.0.as_deref_mut();
        while let Some(node) = next {
            match name.cmp(node.name.borrow()) {
                Ordering::Equal => return Some(&mut node.value),
                order => next = node.children[usize::from(order.is_gt())].as_deref_mut(),
            }
        }
        None
    }

    pub fn publish(&mut self, entry: Box<Node<K, V>>) {
        publish(&mut self.0, entry);
    }

    pub fn insert_owned(&mut self, name: K, value: V) -> Result<()> {
        self.publish(Node::new(name, value)?);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        // The minimum AVL population doubles at least every two levels.
        // Even a tree containing usize::MAX nodes fits this traversal stack.
        let mut path = [None; 2 * usize::BITS as usize];
        let mut depth = 0usize;
        let mut next = self.0.as_deref();
        core::iter::from_fn(move || {
            while let Some(node) = next {
                path[depth] = Some(node);
                depth += 1;
                next = node.children[0].as_deref();
            }
            depth = depth.checked_sub(1)?;
            let node = path[depth].take().unwrap();
            next = node.children[1].as_deref();
            Some((&node.name, &node.value))
        })
    }
}

impl EnvBindings {
    pub fn prepare(name: &str, value: Option<Value>) -> Result<Box<Node>> {
        let mut owned = String::new();
        owned
            .try_reserve_exact(name.len())
            .map_err(|_| Error::allocation_failed("Cannot allocate binding name"))?;
        owned.push_str(name);
        Node::new(owned, value)
    }

    pub fn insert(&mut self, name: &str, value: Option<Value>) -> Result<()> {
        if let Some(previous) = self.get_mut(name) {
            *previous = value;
        } else {
            self.publish(Self::prepare(name, value)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{collections::BTreeMap, format};

    fn check_height(link: &Link) -> u8 {
        let Some(node) = link else { return 0 };
        let left = check_height(&node.children[0]);
        let right = check_height(&node.children[1]);
        assert!(left.abs_diff(right) <= 1);
        assert_eq!(node.height, 1 + left.max(right));
        node.height
    }

    #[test]
    fn lexical_iteration_lookup_and_replacement_match_ordered_map() {
        for (start, step) in [(0, 1), (4092, 4092), (240, 43)] {
            let mut bindings = EnvBindings::default();
            let mut expected = BTreeMap::new();
            for i in 0..4093 {
                let k = (start + step * i) % 4093;
                let name = format!("v{k:04}");
                let value = Some(Value::Object(k));
                bindings.insert(&name, value.clone()).unwrap();
                expected.insert(name, value);
            }
            for name in ["", "\0internal", "变量", "v0030", "v1900"] {
                bindings.insert(name, None).unwrap();
                expected.insert(name.into(), None);
            }
            check_height(&bindings.0);
            assert!(bindings.iter().eq(expected.iter()));
            for (name, value) in &expected {
                assert_eq!(bindings.get(name), Some(value));
            }
            assert!(bindings.get("missing").is_none());
        }
    }
}
