//! Element attributes, kept in source order.

use std::num::NonZeroU32;

/// The attributes of an element, in the order the source lists them.
///
/// Names are unique: when the source repeats a name, the first occurrence wins, as in browsers.
/// Lookup compares the stored name exactly, so it is case-sensitive. Two values are equal only
/// if they list the same pairs in the same order.
///
/// # Examples
///
/// ```
/// use scrape_core::Soup;
///
/// let soup = Soup::parse(r#"<a href="/x" id="top" href="/y">x</a>"#);
/// let link = soup.find("a")?.expect("the input has a link");
/// let attrs = link.attrs().expect("a tag is an element");
///
/// assert_eq!(attrs.get("href"), Some("/x"));
/// assert_eq!(attrs.iter().collect::<Vec<_>>(), [("href", "/x"), ("id", "top")]);
/// # Ok::<(), scrape_core::Error>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attributes {
    pairs: Vec<(String, String)>,
    // Positions counted from 1: selectors ask for `id` and `class` on every ancestor.
    id: Option<NonZeroU32>,
    class: Option<NonZeroU32>,
}

impl Attributes {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self { pairs: Vec::with_capacity(capacity), ..Self::default() }
    }

    /// Appends a pair whose name the caller knows to be absent; checking here is quadratic.
    pub(crate) fn push_absent(&mut self, name: String, value: String) {
        let position = u32::try_from(self.pairs.len() + 1).ok().and_then(NonZeroU32::new);
        match name.as_str() {
            "id" => self.id = position,
            "class" => self.class = position,
            _ => {}
        }
        self.pairs.push((name, value));
    }

    /// Returns the value of the attribute called `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        match name {
            "id" => self.value_at(self.id),
            "class" => self.value_at(self.class),
            _ => self.iter().find_map(|(key, value)| (key == name).then_some(value)),
        }
    }

    fn value_at(&self, position: Option<NonZeroU32>) -> Option<&str> {
        let (_, value) = self.pairs.get(position?.get() as usize - 1)?;
        Some(value)
    }

    /// Returns whether an attribute called `name` is present, with or without a value.
    #[must_use]
    pub fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Returns the number of attributes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.pairs.len()
    }

    /// Returns whether the element has no attributes.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Returns the `(name, value)` pairs in source order.
    #[must_use]
    pub fn iter(&self) -> AttributesIter<'_> {
        AttributesIter(self.pairs.iter())
    }
}

impl<'a> IntoIterator for &'a Attributes {
    type Item = (&'a str, &'a str);
    type IntoIter = AttributesIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Iterator over the `(name, value)` pairs of [`Attributes`], in source order.
#[derive(Debug, Clone)]
pub struct AttributesIter<'a>(std::slice::Iter<'a, (String, String)>);

impl<'a> Iterator for AttributesIter<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(name, value)| (name.as_str(), value.as_str()))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for AttributesIter<'_> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_and_class_are_found_at_any_position() {
        let mut attributes = Attributes::default();
        assert_eq!((attributes.get("id"), attributes.get("class")), (None, None));

        for (name, value) in [("a", "1"), ("class", "c"), ("b", "2"), ("id", "i")] {
            attributes.push_absent(name.to_owned(), value.to_owned());
        }

        assert_eq!(attributes.get("id"), Some("i"));
        assert_eq!(attributes.get("class"), Some("c"));
        assert_eq!(attributes.get("b"), Some("2"));
        assert_eq!(attributes.get("ID"), None);
    }
}
