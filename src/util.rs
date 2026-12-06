//! Small shared utilities.

use crate::Error;

/// A vector with at least one element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonEmpty<T> {
    pub head: T,
    pub tail: Vec<T>,
}

impl<T> NonEmpty<T> {
    /// Wrap a vector, failing with [`Error::EmptyList`] when it is empty.
    pub fn new(v: Vec<T>) -> Result<Self, Error> {
        let mut iter = v.into_iter();
        match iter.next() {
            Some(head) => Ok(NonEmpty {
                head,
                tail: iter.collect(),
            }),
            None => Err(Error::EmptyList("list must not be empty".to_string())),
        }
    }

    /// Iterate over all elements, head first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.head).chain(&self.tail)
    }

    /// The number of elements; always at least 1.
    pub fn len(&self) -> usize {
        1 + self.tail.len()
    }

    /// Always `false`; a [`NonEmpty`] has at least one element.
    pub fn is_empty(&self) -> bool {
        false
    }
}

impl<T: Clone> NonEmpty<T> {
    /// All elements as a vector, head first.
    pub fn to_vec(&self) -> Vec<T> {
        self.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonempty_wraps_only_non_empty_vectors() {
        assert!(NonEmpty::new(Vec::<usize>::new()).is_err());
        let ne = NonEmpty::new(vec![1, 2, 3]).unwrap();
        assert_eq!(ne.head, 1);
        assert_eq!(ne.tail, vec![2, 3]);
        assert_eq!(ne.len(), 3);
        assert!(!ne.is_empty());
        assert_eq!(ne.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(ne.to_vec(), vec![1, 2, 3]);
    }
}
