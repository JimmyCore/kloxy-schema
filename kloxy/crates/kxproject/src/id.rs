//! Ids per object kind and the table that gives them.

use std::collections::BTreeMap;
use std::marker::PhantomData;

/// Id of an object of kind `T`, unique in its project and never given again. Typed, so an id of a plant cannot be
/// passed where a company is meant.
pub struct Id<T> {
    n: u32,
    kind: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// Only for stores and tests.
    pub const fn from_u32(n: u32) -> Id<T> {
        Id { n, kind: PhantomData }
    }

    /// Only for stores.
    pub const fn as_u32(self) -> u32 {
        self.n
    }
}

// Written by hand: derived impls would ask `T` for the same traits.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.n == other.n
    }
}
impl<T> Eq for Id<T> {}
impl<T> std::hash::Hash for Id<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.n.hash(state)
    }
}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.n.cmp(&other.n)
    }
}
impl<T> Default for Id<T> {
    fn default() -> Self {
        Id::from_u32(0)
    }
}
impl<T> std::fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.n)
    }
}
impl<T> std::fmt::Display for Id<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.n)
    }
}

/// The objects of one kind by id. Ids start at 1 and are never given again, also after a delete.
#[derive(Clone, Debug, PartialEq)]
pub struct Table<T> {
    items: BTreeMap<Id<T>, T>,
    next: u32,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Table { items: BTreeMap::new(), next: 1 }
    }
}

impl<T> Table<T> {
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.items.get(&id)
    }

    pub fn contains(&self, id: Id<T>) -> bool {
        self.items.contains_key(&id)
    }

    /// In the order of the ids.
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.items.iter().map(|(k, v)| (*k, v))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The id the next new object gets.
    pub fn next_id(&self) -> Id<T> {
        Id::from_u32(self.next)
    }

    pub(crate) fn insert(&mut self, item: T) -> Id<T> {
        let id = Id::from_u32(self.next);
        self.next += 1;
        self.items.insert(id, item);
        id
    }

    pub(crate) fn replace(&mut self, id: Id<T>, item: T) -> Option<T> {
        match self.items.get_mut(&id) {
            Some(slot) => Some(std::mem::replace(slot, item)),
            None => None,
        }
    }

    pub(crate) fn remove(&mut self, id: Id<T>) -> Option<T> {
        self.items.remove(&id)
    }

    /// Puts a removed object back under its old id.
    pub(crate) fn restore(&mut self, id: Id<T>, item: T) {
        self.next = self.next.max(id.n + 1);
        self.items.insert(id, item);
    }

    /// Takes back the object just added, as if it never was: its id is free again.
    pub(crate) fn unadd(&mut self, id: Id<T>) {
        self.items.remove(&id);
        if id.n + 1 == self.next {
            self.next = id.n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_never_given_again() {
        let mut t: Table<&str> = Table::default();
        let a = t.insert("a");
        let b = t.insert("b");
        t.remove(b);
        let c = t.insert("c");
        assert_eq!((a.as_u32(), b.as_u32(), c.as_u32()), (1, 2, 3));
        assert_eq!(t.len(), 2);
        assert_eq!(t.next_id().as_u32(), 4);
    }

    #[test]
    fn replace_needs_an_existing_object() {
        let mut t: Table<&str> = Table::default();
        assert_eq!(t.replace(Id::from_u32(1), "x"), None);
        assert!(t.is_empty());
        let a = t.insert("a");
        assert_eq!(t.replace(a, "b"), Some("a"));
        assert_eq!(t.get(a), Some(&"b"));
    }
}
