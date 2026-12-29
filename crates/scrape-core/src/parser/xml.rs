//! XML parsing into the same arena DOM as HTML, on the tokenizer of `quick-xml`.
//!
//! Names are kept verbatim and no DTD entity is ever expanded. Strict mode reports the first
//! malformation; the default mode recovers from it, as documented on
//! [`Soup::parse_xml`](crate::Soup::parse_xml).

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt::Display,
    ops::ControlFlow,
};

use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};

use super::{ParseError, ParseResult, is_html_whitespace};
use crate::{
    SoupConfig,
    dom::{Attributes, Building, Document, DocumentImpl, Namespace, NodeId},
};

const BARE_AMPERSAND: &str = "`&` that starts no reference";

/// Parses `xml`, which is not blank and has no byte order mark, into a document.
///
/// # Errors
///
/// Returns [`ParseError::MaxDepthExceeded`] in both modes, and [`ParseError::MalformedXml`] in
/// strict mode.
pub fn parse_xml_document(
    xml: &str,
    config: &SoupConfig,
    capacity: usize,
) -> ParseResult<Document> {
    let input = normalize_line_ends(xml);
    let mut builder = Builder {
        input: &input,
        config,
        document: DocumentImpl::<Building>::with_capacity(capacity),
        at: 0,
        open: Vec::new(),
        open_names: HashMap::new(),
        run: String::new(),
        leading_comments: Vec::new(),
    };
    builder.read()?;
    builder.finish()
}

/// XML reads CR LF and a lone CR as LF; a referenced `&#13;` stays a CR.
fn normalize_line_ends(xml: &str) -> Cow<'_, str> {
    if xml.contains('\r') {
        Cow::Owned(xml.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(xml)
    }
}

/// Whether element content continues after a start tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag {
    Open,
    SelfClosing,
}

struct Builder<'a> {
    input: &'a str,
    config: &'a SoupConfig,
    document: DocumentImpl<Building>,
    /// Byte position of the token being read, for the line of an error.
    at: usize,
    open: Vec<NodeId>,
    /// How many open elements have each name, so that a stray end tag costs no walk of `open`.
    open_names: HashMap<String, usize>,
    /// Text, CDATA and references since the last markup.
    run: String,
    /// Comments seen before the root element, which adopts them as the HTML parser does.
    leading_comments: Vec<NodeId>,
}

impl Builder<'_> {
    fn read(&mut self) -> ParseResult<()> {
        let strict = self.config.strict_mode;
        if strict && let Some(at) = self.input.find(|c| !is_xml_char(c)) {
            self.at = at;
            return Err(self.malformed("character that XML does not allow"));
        }

        let input = self.input;
        // Where `reader` started in `input`. The reader skips a byte order mark without counting
        // it, so it is never given one.
        let mut base = input.len() - input.trim_start_matches('\u{feff}').len();
        let mut reader = tokenizer(&input[base..], strict);

        loop {
            let read = usize::try_from(reader.buffer_position()).unwrap_or(input.len());
            let position = input.len().min(base + read);
            let rest = input.get(position..).unwrap_or_default();
            if !strict && rest.strip_prefix('<').is_some_and(|after| !starts_markup(after)) {
                // The reader would take this `<` for markup, so it is passed as text here.
                let end = rest[1..].find(['<', '&']).map_or(input.len(), |at| position + 1 + at);
                self.text(&input[position..end])?;
                base = end;
                reader = tokenizer(&input[end..], strict);
                continue;
            }
            self.at = input.len() - rest.trim_ascii_start().len();

            let flow = match reader.read_event() {
                Ok(Event::Start(tag)) => self.element(&tag, Tag::Open)?,
                Ok(Event::Empty(tag)) => self.element(&tag, Tag::SelfClosing)?,
                Ok(Event::End(tag)) => {
                    self.end_element(tag.name().into_inner())?;
                    ControlFlow::Continue(())
                }
                Ok(Event::Text(text)) => {
                    self.text(&text)?;
                    ControlFlow::Continue(())
                }
                Ok(Event::CData(data)) => {
                    self.text(&data)?;
                    ControlFlow::Continue(())
                }
                Ok(Event::GeneralRef(reference)) => {
                    self.reference(&reference)?;
                    ControlFlow::Continue(())
                }
                Ok(Event::Comment(comment)) => {
                    self.comment(&comment)?;
                    ControlFlow::Continue(())
                }
                Ok(Event::PI(instruction)) => self.drop_markup(
                    (!is_name(instruction.target()))
                        .then_some("processing instruction without a target name"),
                )?,
                Ok(Event::DocType(_)) => self.drop_markup(
                    self.document.root().map(|_| "DOCTYPE after the start of the root element"),
                )?,
                Ok(Event::Decl(_)) => self.drop_markup(None)?,
                Ok(Event::Eof) => ControlFlow::Break(()),
                // The reader has consumed the construct and can go on.
                Err(quick_xml::Error::IllFormed(error)) => {
                    self.recover(error)?;
                    ControlFlow::Continue(())
                }
                Err(error) => {
                    self.recover(error)?;
                    ControlFlow::Break(())
                }
            };
            if flow.is_break() {
                return Ok(());
            }
        }
    }

    /// Passes over markup the tree has no node for. `fault` is why it is not well formed.
    fn drop_markup(&mut self, fault: Option<&str>) -> ParseResult<ControlFlow<()>> {
        if let Some(fault) = fault {
            self.recover(fault)?;
        }
        self.flush_text()?;
        Ok(ControlFlow::Continue(()))
    }

    fn malformed(&self, message: impl Display) -> ParseError {
        ParseError::MalformedXml { message: message.to_string(), line: self.line() }
    }

    fn line(&self) -> usize {
        let before = self.input.get(..self.at).unwrap_or(self.input);
        1 + before.matches('\n').count()
    }

    /// Fails in strict mode; the default mode goes on with its recovery.
    fn recover(&self, message: impl Display) -> ParseResult<()> {
        if self.config.strict_mode { Err(self.malformed(message)) } else { Ok(()) }
    }

    /// Checks the depth of a node about to be added to the innermost open element.
    fn check_depth(&self) -> ParseResult<()> {
        if self.open.len() < self.config.max_depth {
            return Ok(());
        }
        Err(ParseError::MaxDepthExceeded { max_depth: self.config.max_depth, line: self.line() })
    }

    fn element(&mut self, tag: &BytesStart<'_>, form: Tag) -> ParseResult<ControlFlow<()>> {
        self.flush_text()?;
        let name = tag.name().into_inner();
        if self.open.is_empty() && self.document.root().is_some() {
            self.recover("element after the root element")?;
            return Ok(ControlFlow::Break(()));
        }
        // ASSUMPTION: strict mode also rejects what XML 1.0 names invalid; recovery keeps it.
        if self.config.strict_mode && !is_name(name) {
            return Err(self.malformed("invalid element name"));
        }
        self.check_depth()?;

        let attributes = self.attributes(tag)?;
        let id = self.document.create_element_in(Namespace::Xml, name, attributes);
        if let Some(&parent) = self.open.last() {
            self.document.append_child(parent, id);
        } else {
            self.document.set_root(id);
            for comment in std::mem::take(&mut self.leading_comments) {
                self.document.append_child(id, comment);
            }
        }
        if form == Tag::Open {
            self.open.push(id);
            *self.open_names.entry(name.to_owned()).or_default() += 1;
        }
        Ok(ControlFlow::Continue(()))
    }

    fn attributes(&self, tag: &BytesStart<'_>) -> ParseResult<Attributes> {
        let strict = self.config.strict_mode;
        let mut pairs = if strict { tag.attributes() } else { tag.html_attributes() };
        pairs.with_checks(false);

        let mut attributes = Attributes::default();
        let mut names = HashSet::new();
        for pair in pairs {
            let pair = match pair {
                Ok(pair) => pair,
                Err(error) => {
                    self.recover(error)?;
                    continue;
                }
            };
            let name = pair.key.into_inner();
            if strict && (!is_name(name) || pair.value.contains('<')) {
                return Err(self.malformed("invalid attribute"));
            }
            if !names.insert(name) {
                self.recover("duplicate attribute")?;
                continue;
            }
            let (value, fault) = decode_attribute(&pair.value);
            if let Some(fault) = fault {
                self.recover(fault)?;
            }
            attributes.push_absent(name.to_owned(), value);
        }
        Ok(attributes)
    }

    fn end_element(&mut self, written: &str) -> ParseResult<()> {
        self.flush_text()?;
        let name = written.split_ascii_whitespace().next().unwrap_or_default();
        if name.len() != written.len() {
            self.recover("malformed end tag")?;
        }
        if self.open_names.get(name).is_none_or(|&count| count == 0) {
            return self.recover("end tag without an open element");
        }
        while let Some(id) = self.open.pop() {
            let closed =
                self.document.get(id).and_then(|node| node.kind.tag_name()).unwrap_or_default();
            if let Some(count) = self.open_names.get_mut(closed) {
                *count -= 1;
            }
            if closed == name {
                break;
            }
            self.recover("end tag does not match the open element")?;
        }
        Ok(())
    }

    fn text(&mut self, content: &str) -> ParseResult<()> {
        if !self.open.is_empty() {
            self.run.push_str(content);
        } else if !is_html_whitespace(content) {
            self.recover("text outside the root element")?;
        }
        Ok(())
    }

    fn reference(&mut self, name: &str) -> ParseResult<()> {
        if self.open.is_empty() {
            return self.recover("reference outside the root element");
        }
        push_reference(&mut self.run, name).map_or(Ok(()), |fault| self.recover(fault))
    }

    /// Turns the pending run into text of the innermost open element. A run that follows a
    /// skipped comment joins the text before it, unless it is blank.
    fn flush_text(&mut self) -> ParseResult<()> {
        let Some(&parent) = self.open.last() else { return Ok(()) };
        // ASSUMPTION: white space is blank also when it was written as references.
        let skipped = self.run.is_empty()
            || !self.config.preserve_whitespace && is_html_whitespace(&self.run);
        if !skipped && !self.document.try_append_text_to_last_child(parent, &self.run) {
            self.check_depth()?;
            let text = self.document.create_text(self.run.as_str());
            self.document.append_child(parent, text);
        }
        self.run.clear();
        Ok(())
    }

    fn comment(&mut self, content: &str) -> ParseResult<()> {
        self.flush_text()?;
        if !self.config.include_comments {
            return Ok(());
        }
        // ASSUMPTION: comments outside the root go inside it, as the HTML parser places them.
        let parent = self.open.last().copied().or_else(|| self.document.root());
        if parent.is_some() {
            self.check_depth()?;
        }
        let comment = self.document.create_comment(content);
        match parent {
            Some(parent) => self.document.append_child(parent, comment),
            None => self.leading_comments.push(comment),
        }
        Ok(())
    }

    fn finish(mut self) -> ParseResult<Document> {
        self.at = self.input.len();
        self.flush_text()?;
        if !self.open.is_empty() {
            self.recover("element is not closed")?;
        }
        if self.document.root().is_none() {
            self.recover("no root element")?;
        }
        Ok(self.document.build())
    }
}

fn tokenizer(input: &str, strict: bool) -> Reader<&[u8]> {
    let mut reader = Reader::from_str(input);
    let settings = reader.config_mut();
    settings.check_end_names = false;
    settings.allow_unmatched_ends = true;
    settings.allow_dangling_amp = !strict;
    settings.check_comments = strict;
    reader
}

/// Whether the `<` before `rest` can begin markup. Any other `<`, as in `1 < 2`, is text in the
/// default mode.
fn starts_markup(rest: &str) -> bool {
    if let Some(bang) = rest.strip_prefix('!') {
        // The reader takes `DOCTYPE` in any case, `[CDATA[` only as written here.
        return bang.starts_with("--")
            || bang.starts_with("[CDATA[")
            || bang.get(..7).is_some_and(|start| start.eq_ignore_ascii_case("DOCTYPE"));
    }
    if let Some(target) = rest.strip_prefix('?') {
        return target.starts_with(is_name_start_char);
    }
    let name = rest.strip_prefix('/').unwrap_or(rest);
    // A name that runs into another `<` is no tag either, as in `x<y</a>`.
    name.starts_with(is_name_start_char)
        && name
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>' | '<'))
            .is_none_or(|end| !name[end..].starts_with('<'))
}

/// What the text between `&` and `;` stands for.
enum Reference {
    Char(char),
    /// An entity that a DTD may declare.
    Entity,
    /// A character reference to a character XML does not allow.
    Disallowed,
    NotOne,
}

fn classify_reference(name: &str) -> Reference {
    match name {
        "lt" => Reference::Char('<'),
        "gt" => Reference::Char('>'),
        "amp" => Reference::Char('&'),
        "apos" => Reference::Char('\''),
        "quot" => Reference::Char('"'),
        _ => match name.strip_prefix('#') {
            Some(number) => classify_char_reference(number),
            None if is_name(name) => Reference::Entity,
            None => Reference::NotOne,
        },
    }
}

fn classify_char_reference(number: &str) -> Reference {
    let (digits, radix) = number.strip_prefix('x').map_or((number, 10), |hex| (hex, 16));
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Reference::NotOne;
    }
    u32::from_str_radix(digits, radix)
        .ok()
        .and_then(char::from_u32)
        .filter(|&c| is_xml_char(c))
        .map_or(Reference::Disallowed, Reference::Char)
}

/// Appends what `&name;` stands for, or the reference as written, and returns what is wrong with
/// it. Text and attribute values share this rule.
fn push_reference(out: &mut String, name: &str) -> Option<&'static str> {
    let fault = match classify_reference(name) {
        Reference::Char(c) => {
            out.push(c);
            return None;
        }
        Reference::Entity => None,
        Reference::Disallowed => Some("reference to a character that XML does not allow"),
        Reference::NotOne => Some(BARE_AMPERSAND),
    };
    out.push('&');
    out.push_str(name);
    out.push(';');
    fault
}

/// Decodes the references of an attribute value and returns the first fault among them.
/// Literal white space becomes a space, as XML normalizes attribute values.
fn decode_attribute(raw: &str) -> (String, Option<&'static str>) {
    let push_normalized = |value: &mut String, text: &str| {
        value.extend(text.chars().map(|c| if matches!(c, '\t' | '\n') { ' ' } else { c }));
    };
    let mut value = String::with_capacity(raw.len());
    let mut fault = None;
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        push_normalized(&mut value, &rest[..at]);
        rest = &rest[at + 1..];
        // Stopping at the next `&` keeps a value full of them linear.
        let end = rest.find(|c: char| matches!(c, ';' | '&') || c.is_ascii_whitespace());
        if let Some(end) = end.filter(|&end| rest[end..].starts_with(';')) {
            if let Some(found) = push_reference(&mut value, &rest[..end]) {
                fault.get_or_insert(found);
            }
            rest = &rest[end + 1..];
        } else {
            value.push('&');
            fault.get_or_insert(BARE_AMPERSAND);
        }
    }
    push_normalized(&mut value, rest);
    (value, fault)
}

/// The `Char` production of XML 1.0.
const fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

/// The `Name` production of XML 1.0, fifth edition.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_name_start_char)
        && chars.all(|c| {
            is_name_start_char(c)
                || matches!(c, '-' | '.' | '0'..='9' | '\u{b7}')
                || matches!(c, '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
        })
}

const fn is_name_start_char(c: char) -> bool {
    matches!(
        c,
        ':' | '_'
            | 'A'..='Z'
            | 'a'..='z'
            | '\u{c0}'..='\u{d6}'
            | '\u{d8}'..='\u{f6}'
            | '\u{f8}'..='\u{2ff}'
            | '\u{370}'..='\u{37d}'
            | '\u{37f}'..='\u{1fff}'
            | '\u{200c}'..='\u{200d}'
            | '\u{2070}'..='\u{218f}'
            | '\u{2c00}'..='\u{2fef}'
            | '\u{3001}'..='\u{d7ff}'
            | '\u{f900}'..='\u{fdcf}'
            | '\u{fdf0}'..='\u{fffd}'
            | '\u{10000}'..='\u{effff}'
    )
}

#[cfg(test)]
mod tests {
    use std::{
        assert_matches,
        time::{Duration, Instant},
    };

    use super::*;

    #[test]
    fn test_attribute_values_decode_references_and_normalize_white_space() {
        assert_eq!(decode_attribute("a\tb\n&#10;&lt;&x;"), ("a b \n<&x;".to_owned(), None));
        assert_eq!(decode_attribute("& &amp; &#X41;").0, "& & &#X41;");
        assert_eq!(decode_attribute("&&&amp").1, Some(BARE_AMPERSAND));
    }

    #[test]
    fn test_many_ampersands_in_one_value_are_decoded_in_linear_time() {
        let raw = "&".repeat(1_000_000) + ";";
        let started = Instant::now();

        assert_eq!(decode_attribute(&raw).0, raw);
        // Linear decoding takes milliseconds, quadratic decoding minutes.
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn test_names() {
        for name in ["a", "Media:Title", "_x-1.y", "\u{e9}"] {
            assert!(is_name(name), "{name}");
        }
        for name in ["", "1a", "-a", "a b", "a<"] {
            assert!(!is_name(name), "{name}");
        }
    }

    fn parse(xml: &str) -> crate::Soup {
        crate::Soup::parse_xml(xml, SoupConfig::default()).unwrap()
    }

    fn strict_result(xml: &str) -> ParseResult<crate::Soup> {
        crate::Soup::parse_xml(xml, SoupConfig::builder().strict_mode(true).build())
    }

    #[test]
    fn test_less_than_sign_that_starts_no_markup_is_text() {
        for text in [
            "1 < 2",
            "<3",
            "a <= b",
            "<<",
            "<>",
            "a </ b",
            "</>",
            "<!important",
            "<![if]",
            "<? x",
            "x<y",
            "a<\u{feff}",
            "&<&lt <",
        ] {
            let xml = format!("<r><item><t>{text}</t></item><item><t>next</t></item><end/></r>");
            let soup = parse(&xml);

            assert_eq!(soup.select_text("t").unwrap(), [text, "next"], "{text}");
            assert!(soup.find("r > end").unwrap().is_some(), "{text}");
            assert_matches!(strict_result(&xml), Err(ParseError::MalformedXml { .. }), "{text}");
        }
    }

    #[test]
    fn test_cdata_in_another_case_is_text() {
        for keyword in ["cdata", "Cdata"] {
            let xml = format!("<r><a><![{keyword}[z]]></a><b>after</b></r>");
            let soup = parse(&xml);

            assert_eq!(
                soup.select_text("r > *").unwrap(),
                [format!("<![{keyword}[z]]>"), "after".to_owned()]
            );
            assert_matches!(strict_result(&xml), Err(ParseError::MalformedXml { .. }), "{xml}");
        }
    }

    #[test]
    fn test_strict_mode_rejects_a_nameless_instruction_and_a_late_doctype() {
        for xml in [
            "<r><? x ?></r>",
            "<r><??></r>",
            "<? x ?><r/>",
            "<r><!DOCTYPE <c/></r>",
            "<r><!DOCTYPE r></r>",
            "<r/><!doctype r>",
        ] {
            assert_matches!(strict_result(xml), Err(ParseError::MalformedXml { .. }), "{xml}");
        }

        let prolog = "<?xml version=\"1.0\"?><?style x?><!doctype r><r><?pi?></r>";
        assert!(strict_result(prolog).is_ok());
    }

    #[test]
    fn test_markup_after_a_less_than_sign_is_still_read() {
        let soup = parse("<r>< <a:b/><_c></_c><!--x--><![CDATA[<]]><?pi x?><\u{e9}/></r>");
        let names: Vec<_> =
            soup.select("r > *").unwrap().iter().filter_map(crate::Tag::name).collect();

        assert_eq!(names, ["a:b", "_c", "\u{e9}"]);
        assert_eq!(soup.find("r").unwrap().unwrap().text(), "< <");
    }

    #[test]
    fn test_byte_order_marks_do_not_shift_the_reading_position() {
        let soup = parse("\u{feff}\u{feff}\u{feff}<r>a <3 b</r>");

        assert_eq!(soup.find("r").unwrap().unwrap().text(), "a <3 b");
    }

    #[test]
    fn test_many_less_than_signs_are_read_in_linear_time() {
        for unit in ["<", "< ", "<a", "</", "<!", "<?", "<!<"] {
            let xml = format!("<r>{}</r>", unit.repeat(300_000));
            let started = Instant::now();

            parse(&xml);

            // Linear reading takes milliseconds, quadratic reading minutes.
            assert!(started.elapsed() < Duration::from_secs(20), "{unit}");
        }
    }

    #[test]
    fn test_written_white_space_references_survive_a_round_trip() {
        let soup = parse("<a x=\"1&#10;2&#9;3&#13;4\">t&#13;u\nv</a>");
        let again = parse(&soup.to_html());
        let root = again.find("a").unwrap().unwrap();

        assert_eq!(root.get("x"), Some("1\n2\t3\r4"));
        assert_eq!(root.text(), "t\ru\nv");
    }
}
