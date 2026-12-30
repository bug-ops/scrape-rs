//! A parsed input as one run reads it: without the excluded subtrees, and with the base its links
//! are resolved against.

use std::{borrow::Cow, collections::HashSet};

use scrape_core::{CompiledSelector, Document, NodeId, Soup, Tag, TextOptions};

#[cfg(feature = "url")]
use crate::urls::{AbsoluteUrls, Bases, is_html_base, resolve};

/// How the pieces of text of a match are joined, as `--separator` and `--strip` say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextStyle<'a> {
    /// Put between two pieces.
    pub separator: &'a str,
    /// Trim each piece and leave out the empty ones.
    pub strip: bool,
}

impl<'a> TextStyle<'a> {
    /// The same as options of the library.
    fn options(self) -> TextOptions<'a> {
        TextOptions::new().separator(self.separator).strip(self.strip)
    }
}

/// What the command line says about reading a document, the same for every input.
#[derive(Debug, Default)]
pub struct Reading {
    /// Elements whose text is left out of their ancestors.
    pub exclude: Option<CompiledSelector>,
    /// Set by `--absolute-urls`.
    #[cfg(feature = "url")]
    pub absolute: Option<AbsoluteUrls>,
}

impl Reading {
    /// Readies `soup` for the queries of a run. `address` is where it was fetched from.
    #[cfg_attr(
        not(feature = "url"),
        expect(unused_variables, reason = "only links are resolved against it")
    )]
    pub fn prepare(&self, soup: Soup, address: Option<&str>) -> Parsed {
        let excluded = self
            .exclude
            .as_ref()
            .map(|selector| soup.select_compiled(selector).iter().map(Tag::node_id).collect());
        #[cfg(feature = "url")]
        let bases = self
            .absolute
            .as_ref()
            .map_or_else(Bases::default, |absolute| absolute.bases_of(&soup, address));
        Parsed {
            soup,
            excluded,
            #[cfg(feature = "url")]
            bases,
        }
    }
}

/// A document ready to be queried, and how values are taken from its elements.
#[derive(Debug)]
pub struct Parsed {
    /// The document.
    pub soup: Soup,
    /// The elements `--exclude` matches, if it was given.
    excluded: Option<HashSet<NodeId>>,
    /// What relative links are resolved against, with `--absolute-urls`.
    #[cfg(feature = "url")]
    bases: Bases,
}

impl Parsed {
    /// The element `id` of the document.
    pub fn tag(&self, id: NodeId) -> Tag<'_> {
        Tag::new(self.soup.document(), id)
    }

    /// The text of `tag`, without the excluded elements below it.
    pub fn text(&self, tag: &Tag<'_>, style: TextStyle<'_>) -> String {
        self.excluded.as_ref().map_or_else(
            || tag.text_with(&style.options()),
            |excluded| text_without(tag.document(), tag.node_id(), excluded, style),
        )
    }

    /// The value of the attribute `name`, as it is printed.
    pub fn attribute(&self, tag: &Tag<'_>, name: &str) -> Option<String> {
        tag.get(name).map(|value| self.printed_value(tag, name, value).into_owned())
    }

    /// The attributes of `tag` in source order, as they are printed.
    pub fn attributes(&self, tag: &Tag<'_>) -> Option<Vec<(String, String)>> {
        tag.attrs().map(|attributes| {
            attributes
                .iter()
                .map(|(name, value)| {
                    (name.to_owned(), self.printed_value(tag, name, value).into_owned())
                })
                .collect()
        })
    }

    #[cfg_attr(
        not(feature = "url"),
        expect(
            unused_variables,
            clippy::unused_self,
            reason = "only the `url` build resolves links"
        )
    )]
    fn printed_value<'v>(&self, tag: &Tag<'_>, name: &str, value: &'v str) -> Cow<'v, str> {
        #[cfg(feature = "url")]
        {
            let Bases { links, address } = &self.bases;
            let base = if links.is_some() && is_html_base(tag) { address } else { links };
            if let Some(resolved) = base.as_ref().and_then(|base| resolve(base, name, value)) {
                return Cow::Owned(resolved);
            }
        }
        Cow::Borrowed(value)
    }
}

/// [`Tag::text_with`] that skips the subtrees of `excluded` below `root`.
///
/// The library cannot leave subtrees out, so this repeats how it splits text into pieces: a piece
/// is a run of sibling text nodes separated by comments only.
fn text_without(
    doc: &Document,
    root: NodeId,
    excluded: &HashSet<NodeId>,
    style: TextStyle<'_>,
) -> String {
    let mut text = Pieces { joined: String::new(), style, started: false };
    let mut piece: Option<String> = None;
    let mut last = None;
    // A stack keeps deep documents off the call stack; the next sibling waits below the children.
    let mut pending: Vec<NodeId> = doc.first_child(root).into_iter().collect();

    while let Some(id) = pending.pop() {
        pending.extend(doc.next_sibling(id));
        if excluded.contains(&id) {
            continue;
        }
        pending.extend(doc.first_child(id));
        let Some(content) = doc.get(id).and_then(|node| node.kind().as_text()) else { continue };
        match &mut piece {
            Some(run) if last.is_some_and(|last| continues(doc, last, id)) => run.push_str(content),
            _ => {
                if let Some(run) = piece.replace(content.to_owned()) {
                    text.push(&run);
                }
            }
        }
        last = Some(id);
    }
    if let Some(run) = piece {
        text.push(&run);
    }
    text.joined
}

/// Whether only comments stand between the sibling `previous` and `node`.
fn continues(doc: &Document, previous: NodeId, node: NodeId) -> bool {
    std::iter::successors(doc.prev_sibling(node), |&id| doc.prev_sibling(id))
        .find(|&id| !doc.get(id).is_some_and(|sibling| sibling.kind().is_comment()))
        == Some(previous)
}

struct Pieces<'a> {
    joined: String,
    style: TextStyle<'a>,
    started: bool,
}

impl Pieces<'_> {
    fn push(&mut self, piece: &str) {
        let piece = if self.style.strip { piece.trim() } else { piece };
        if self.style.strip && piece.is_empty() {
            return;
        }
        if std::mem::replace(&mut self.started, true) {
            self.joined.push_str(self.style.separator);
        }
        self.joined.push_str(piece);
    }
}

#[cfg(test)]
mod tests {
    use scrape_core::SoupConfig;

    use super::*;

    const PAGES: [&str; 5] = [
        "<div> a <b> b </b><!--c--> d <!--e-->f<i></i> <i>  </i>g\n<template>t</template>h</div>",
        "<div><p><!--c-->a<b>x<!--d--></b><!--e-->y<!--f--></p>\u{a0}<br> z </div>",
        "<div><table><tr><td> 1 <td>2</table> tail <ul>\n <li></li>\n <li>3</ul></div>",
        "<div>a<!--c--><!--d-->b<span></span><!--e-->c</div>",
        "<div></div>",
    ];

    fn options() -> impl Iterator<Item = TextStyle<'static>> {
        ["", "|", " , "]
            .into_iter()
            .flat_map(|separator| [false, true].map(|strip| TextStyle { separator, strip }))
    }

    #[test]
    fn test_excluding_nothing_gives_the_text_of_the_library() {
        for (page, include_comments) in PAGES.iter().flat_map(|p| [(p, false), (p, true)]) {
            let config = SoupConfig::builder().include_comments(include_comments).build();
            let soup = Soup::parse_with_config(page, config).unwrap();
            let root = soup.root().unwrap();
            for tag in std::iter::once(root).chain(root.descendants()) {
                for style in options() {
                    assert_eq!(
                        text_without(tag.document(), tag.node_id(), &HashSet::new(), style),
                        tag.text_with(&style.options()),
                        "{page} {style:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_excluded_elements_keep_the_text_around_them_apart() {
        let reading = Reading {
            exclude: Some(CompiledSelector::compile("div, b").unwrap()),
            #[cfg(feature = "url")]
            absolute: None,
        };
        let page = reading.prepare(Soup::parse("<div>a<b>x<i>y</i></b>c</div>"), None);
        let div = page.soup.find("div").unwrap().unwrap();
        let style = TextStyle { separator: "|", strip: false };

        assert_eq!(page.text(&div, style), "a|c");
    }
}
