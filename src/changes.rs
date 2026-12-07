use crate::ChangeGroup;
use indexmap::IndexMap;

/// Represents the changes that went into a release.
#[derive(Debug, Eq, PartialEq, Default, Clone)]
pub struct Changes(IndexMap<ChangeGroup, Vec<String>>);

impl Changes {
    /// Returns true if there are no changes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, items)| items.is_empty())
    }

    /// Returns an iterator over the change group/list of changes pairs
    #[must_use]
    pub fn iter(&self) -> ChangesIter<'_> {
        ChangesIter(self.0.iter())
    }

    pub(crate) fn add(&mut self, change_group: ChangeGroup, item: impl Into<String>) {
        self.0.entry(change_group).or_default().push(item.into());
    }
}

impl FromIterator<(ChangeGroup, Vec<String>)> for Changes {
    fn from_iter<I: IntoIterator<Item = (ChangeGroup, Vec<String>)>>(iterable: I) -> Self {
        Self(IndexMap::from_iter(iterable))
    }
}

impl<'a> IntoIterator for &'a Changes {
    type Item = (&'a ChangeGroup, &'a Vec<String>);

    type IntoIter = ChangesIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over the change groups and their list of changes.
#[derive(Debug, Clone)]
pub struct ChangesIter<'a>(indexmap::map::Iter<'a, ChangeGroup, Vec<String>>);

impl<'a> Iterator for ChangesIter<'a> {
    type Item = (&'a ChangeGroup, &'a Vec<String>);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for ChangesIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()
    }
}

impl ExactSizeIterator for ChangesIter<'_> {}
