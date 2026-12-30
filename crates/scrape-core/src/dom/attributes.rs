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
    // Positions counted from 1, by the slot of the name.
    positions: [Option<NonZeroU32>; Slot::COUNT],
}

/// The names whose position is kept: selectors ask for them on element after element, many of
/// them on every ancestor.
#[derive(Clone, Copy)]
enum Slot {
    Id,
    Class,
    Lang,
    XmlLang,
    ContentEditable,
    Disabled,
}

impl Slot {
    const COUNT: usize = 6;

    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "id" => Self::Id,
            "class" => Self::Class,
            "lang" => Self::Lang,
            "xml:lang" => Self::XmlLang,
            "contenteditable" => Self::ContentEditable,
            "disabled" => Self::Disabled,
            _ => return None,
        })
    }
}

impl Attributes {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self { pairs: Vec::with_capacity(capacity), ..Self::default() }
    }

    /// Appends a pair whose name the caller knows to be absent; checking here is quadratic.
    pub(crate) fn push_absent(&mut self, name: String, value: String) {
        if let Some(slot) = Slot::of(&name) {
            self.positions[slot as usize] =
                u32::try_from(self.pairs.len() + 1).ok().and_then(NonZeroU32::new);
        }
        self.pairs.push((name, value));
    }

    /// Returns the value of the attribute called `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        if let Some(slot) = Slot::of(name) {
            return self.value_at(self.positions[slot as usize]);
        }
        self.iter().find_map(|(key, value)| (key == name).then_some(value))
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
    fn test_names_with_a_kept_position_are_found_at_any_position() {
        const KEPT: [&str; 6] = ["id", "class", "lang", "xml:lang", "contenteditable", "disabled"];
        let mut attributes = Attributes::default();
        assert!(KEPT.iter().all(|name| attributes.get(name).is_none()));

        attributes.push_absent("a".to_owned(), "1".to_owned());
        for name in KEPT {
            attributes.push_absent(name.to_owned(), format!("{name}!"));
        }
        attributes.push_absent("b".to_owned(), "2".to_owned());

        for name in KEPT {
            assert_eq!(attributes.get(name), Some(format!("{name}!").as_str()), "{name}");
        }
        assert_eq!((attributes.get("a"), attributes.get("b")), (Some("1"), Some("2")));
        assert_eq!(attributes.get("ID"), None);
    }
}
