//! Feeds the tokenizer and tree builder one short piece at a time.
//!
//! A parse stops soon after a limit is passed, and a tag with too many attributes is refused while
//! it is still being read. To that end a piece also ends after each `<` that may open a long
//! construct.

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    ops::ControlFlow,
};

use html5ever::{
    QualName,
    buffer_queue::BufferQueue,
    interface::{TokenizerResult, Tracer},
    tendril::StrTendril,
    tokenizer::{Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts},
    tree_builder::{TreeBuilder, TreeBuilderOpts, create_element},
};

use super::sink::{DocBuilderSink, SinkHandle};
use crate::dom::NodeId;

/// Largest piece handed to the tokenizer at once.
const MAX_PIECE: usize = 4096;
/// Smallest piece, which keeps the two bytes after a `<` together.
const MIN_PIECE: usize = 8;
/// Size of the shared buffers that pieces are cut from.
const BLOCK: usize = 64 * 1024;
/// Longest tag whose `<` need not end a piece.
const SHORT_TAG: usize = 32;
/// Opens a section of text in SVG and `MathML` content.
const CDATA_OPEN: &str = "<![CDATA[";

/// Parses `html` into `sink`, as a whole document or as the content of `context`.
///
/// Returns as soon as a limit is passed, without ending the input.
pub(super) fn feed(sink: DocBuilderSink, html: &str, context: Option<QualName>) -> DocBuilderSink {
    // Only a leading U+FEFF is a byte order mark; any later one is text.
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    let max_attributes = sink.max_attributes();
    let (tree, initial_state) = match context {
        None => (TreeBuilder::new(sink, TreeBuilderOpts::default()), None),
        Some(name) => {
            let element = create_element(&sink, name, Vec::new());
            let tree =
                TreeBuilder::new_for_fragment(sink, element, None, TreeBuilderOpts::default());
            let state = tree.tokenizer_state_for_context_elem(false);
            (tree, Some(state))
        }
    };
    let options = TokenizerOpts { initial_state, discard_bom: false, ..TokenizerOpts::default() };
    let mut feeder = Feeder {
        html,
        tokenizer: Tokenizer::new(
            Watched {
                tree,
                emitted: Cell::new(Emitted::Nothing),
                in_foreign_content: Cell::new(false),
            },
            options,
        ),
        queue: BufferQueue::default(),
        max_attributes,
        piece: max_attributes.saturating_mul(2).clamp(MIN_PIECE, MAX_PIECE),
        // A tag no longer than this cannot pass the limit, as an attribute takes two bytes.
        short_tag: max_attributes.saturating_mul(2).min(SHORT_TAG),
        construct: None,
        cdata_end: 0,
    };
    if feeder.run().is_continue() {
        feeder.tokenizer.end();
    }
    feeder.tokenizer.sink.tree.sink
}

struct Feeder<'a> {
    html: &'a str,
    tokenizer: Tokenizer<Watched>,
    queue: BufferQueue,
    max_attributes: usize,
    piece: usize,
    short_tag: usize,
    construct: Option<Construct>,
    /// End of the last CDATA section found, up to which a `<` is text.
    cdata_end: usize,
}

impl Feeder<'_> {
    /// Feeds the whole input, breaking when a limit is passed.
    fn run(&mut self) -> ControlFlow<()> {
        let mut at = 0;
        while at < self.html.len() {
            let base = at;
            let block_end = self.html.ceil_char_boundary(self.html.len().min(at + BLOCK));
            let block = StrTendril::from_slice(&self.html[base..block_end]);
            while at < block_end {
                let limit = self.html.floor_char_boundary(block_end.min(at + self.piece));
                let end = self.piece_end(at, limit);
                self.push(&block, base, at, end)?;
                at = end;
            }
        }
        ControlFlow::Continue(())
    }

    /// The end of the piece at `at`: just after the first `<` that may open a long construct,
    /// else `limit`.
    fn piece_end(&self, at: usize, limit: usize) -> usize {
        self.html[at..limit]
            .match_indices('<')
            .map(|(offset, _)| at + offset)
            .find(|&lt| !self.opens_nothing_long(lt))
            .map_or(limit, |lt| lt + 1)
    }

    /// Whether the `<` at `lt` is text, or opens at most a tag of `short_tag` bytes.
    ///
    /// Where the `<` stands does not matter: with no quote before it, the next `>` ends any tag
    /// that starts here.
    fn opens_nothing_long(&self, lt: usize) -> bool {
        let bytes = self.html.as_bytes();
        let name = match bytes.get(lt + 1..).unwrap_or_default() {
            [first, ..] if first.is_ascii_alphabetic() => lt + 1,
            [b'/', first, ..] if first.is_ascii_alphabetic() => lt + 2,
            // A comment, a doctype and the like, or `</>`.
            [b'!' | b'?' | b'/', ..] | [] => return false,
            _ => return true,
        };
        bytes
            .get(name..bytes.len().min(lt + self.short_tag))
            .and_then(|tag| tag.iter().find(|&&byte| matches!(byte, b'"' | b'\'' | b'>')))
            == Some(&b'>')
    }

    /// Feeds `html[at..end]`, cut from `block`, which starts at `base`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "both offsets lie within a block of about 64 KiB"
    )]
    fn push(&mut self, block: &StrTendril, base: usize, at: usize, end: usize) -> ControlFlow<()> {
        self.tokenizer.sink.emitted.set(Emitted::Nothing);
        self.queue.push_back(block.subtendril((at - base) as u32, (end - at) as u32));
        while !matches!(self.tokenizer.feed(&self.queue), TokenizerResult::Done) {}

        let tree = &self.tokenizer.sink.tree;
        #[cfg(test)]
        tree.sink.count_fed(end - at);
        if tree.sink.has_passed_limit() {
            return ControlFlow::Break(());
        }
        // Checked after the piece is fed: a `<` in raw text shows by emitting text, not a tag. An
        // open tag therefore holds at most the attributes of one piece more than the limit.
        if self.tokenizer.sink.emitted.get() != Emitted::Other
            && let Some(offset) = self
                .construct
                .as_mut()
                .and_then(|open| open.excess_attribute(self.html, end, self.max_attributes))
        {
            tree.sink.exceed_attributes(line_at(self.html, offset));
            return ControlFlow::Break(());
        }
        // A NUL in a CDATA section brings a token, after which a `<` would open a construct.
        if self.tokenizer.sink.in_foreign_content.take()
            && let Some(open) = &self.construct
            && self.html[open.start..].starts_with(CDATA_OPEN)
        {
            let text = open.start + CDATA_OPEN.len();
            self.cdata_end =
                self.html[text..].find("]]>").map_or(self.html.len(), |offset| text + offset);
        }
        if tree.sink.wants_release() {
            let live = LiveHandles::default();
            tree.trace_handles(&live);
            tree.sink.release_names(&live.0.into_inner());
        }
        self.track_construct(at, end);
        ControlFlow::Continue(())
    }

    /// Remembers the first `<` that no token has followed, after `html[at..end]` was fed.
    ///
    /// A `<` in a CDATA section is text and is not remembered.
    fn track_construct(&mut self, at: usize, end: usize) {
        let closed = self.tokenizer.sink.emitted.get() != Emitted::Nothing
            // `</>` ends itself, though no token follows it.
            || self.construct.as_ref().is_some_and(|open| {
                end >= open.start + 3 && self.html[open.start..].starts_with("</>")
            });
        if closed || self.construct.is_none() {
            let ends_with_lt = end > self.cdata_end && self.html[at..end].ends_with('<');
            self.construct = ends_with_lt.then(|| Construct::new(self.html, end - 1));
        }
    }
}

/// The first token a piece brought, parse errors aside.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Emitted {
    Nothing,
    Tag,
    Other,
}

/// Passes tokens to the tree builder and notes the first of each piece.
///
/// The feeder takes a piece without a token to lie inside a tag, comment or the like, and one that
/// brings something other than a tag first not to lie inside a tag.
struct Watched {
    tree: TreeBuilder<SinkHandle, DocBuilderSink>,
    emitted: Cell<Emitted>,
    /// Set when the tokenizer, at a `<!`, learns that it is in SVG or `MathML` content, where
    /// `<![CDATA[` opens a section.
    in_foreign_content: Cell<bool>,
}

impl TokenSink for Watched {
    type Handle = SinkHandle;

    fn process_token(&self, token: Token, line_number: u64) -> TokenSinkResult<SinkHandle> {
        if self.emitted.get() == Emitted::Nothing {
            match token {
                Token::ParseError(_) => {}
                Token::TagToken(_) => self.emitted.set(Emitted::Tag),
                _ => self.emitted.set(Emitted::Other),
            }
        }
        // The rest of the piece is dropped, so that one token at most goes past a limit.
        if self.tree.sink.has_passed_limit() {
            return TokenSinkResult::Continue;
        }
        self.tree.process_token(token, line_number)
    }

    fn end(&self) {
        self.tree.end();
    }

    // `html5ever` asks this only in the markup declaration open state.
    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        let foreign = self.tree.adjusted_current_node_present_but_not_in_html_namespace();
        if foreign {
            self.in_foreign_content.set(true);
        }
        foreign
    }
}

/// Nodes the tree builder still refers to.
#[derive(Default)]
struct LiveHandles(RefCell<HashSet<NodeId>>);

impl Tracer for LiveHandles {
    type Handle = SinkHandle;

    fn trace_handle(&self, node: &SinkHandle) {
        self.0.borrow_mut().extend(node.node_id());
    }
}

/// A `<` that no token has followed yet, so a tag, comment or the like may be open there.
struct Construct {
    start: usize,
    part: TagPart,
    attributes: usize,
    /// Offset up to which the attributes are counted.
    read: usize,
}

/// Where in a tag the attribute count stands.
#[derive(Clone, Copy)]
enum TagPart {
    TagName,
    BeforeName,
    Name,
    AfterName,
    BeforeValue,
    Quoted(u8),
    Unquoted,
    /// The tag has ended, or there never was one.
    Closed,
}

impl Construct {
    fn new(html: &str, start: usize) -> Self {
        let (part, name) = match html.as_bytes().get(start + 1..).unwrap_or_default() {
            [first, ..] if first.is_ascii_alphabetic() => (TagPart::TagName, start + 1),
            [b'/', first, ..] if first.is_ascii_alphabetic() => (TagPart::TagName, start + 2),
            _ => (TagPart::Closed, start),
        };
        Self { start, part, attributes: 0, read: name }
    }

    /// Counts the attributes up to `end` once the tag is too long to be surely within `max`.
    ///
    /// Returns the offset of the first attribute over the limit. Every attribute takes at least
    /// two bytes, and repeated names count.
    fn excess_attribute(&mut self, html: &str, end: usize, max: usize) -> Option<usize> {
        if end - self.start <= max.saturating_mul(2) {
            return None;
        }
        let unread = html.as_bytes().get(self.read..end)?;
        let from = self.read;
        self.read = end;
        for (offset, &byte) in unread.iter().enumerate() {
            if matches!(self.part, TagPart::Closed) {
                break;
            }
            if self.step(byte) {
                self.attributes += 1;
                if self.attributes > max {
                    return Some(from + offset);
                }
            }
        }
        None
    }

    /// Moves over one byte of a tag, telling whether it begins an attribute.
    const fn step(&mut self, byte: u8) -> bool {
        use TagPart::{
            AfterName, BeforeName, BeforeValue, Closed, Name, Quoted, TagName, Unquoted,
        };

        let space = byte.is_ascii_whitespace();
        let mut starts_attribute = false;
        self.part = match self.part {
            Closed => Closed,
            Quoted(quote) if byte == quote => BeforeName,
            Quoted(quote) => Quoted(quote),
            _ if byte == b'>' => Closed,
            TagName if space || byte == b'/' => BeforeName,
            TagName => TagName,
            BeforeName | AfterName if space => self.part,
            BeforeName | Name | AfterName if byte == b'/' => BeforeName,
            Name | AfterName if byte == b'=' => BeforeValue,
            BeforeName | AfterName => {
                starts_attribute = true;
                Name
            }
            Name if space => AfterName,
            Name => Name,
            BeforeValue if space => BeforeValue,
            BeforeValue if byte == b'"' || byte == b'\'' => Quoted(byte),
            Unquoted if space => BeforeName,
            BeforeValue | Unquoted => Unquoted,
        };
        starts_attribute
    }
}

/// The source line of `offset`, counted from 1; CR, LF and CRLF each end a line.
fn line_at(html: &str, offset: usize) -> usize {
    let bytes = html.as_bytes();
    let breaks = bytes[..offset]
        .iter()
        .enumerate()
        .filter(|&(at, &byte)| byte == b'\n' || byte == b'\r' && bytes.get(at + 1) != Some(&b'\n'))
        .count();
    1 + breaks
}
