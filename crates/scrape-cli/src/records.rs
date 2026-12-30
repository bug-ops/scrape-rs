//! `--each`: one record per match, with named fields read inside it.

use std::{
    collections::HashMap,
    io::{self, Write},
    num::NonZeroUsize,
};

use scrape_core::{CompiledSelector, NodeId, Tag};

use crate::{
    args::NamedSelector,
    document::{Parsed, TextStyle},
    extract::select,
    failure::Failure,
    job::Job,
    output::{OutputContext, RecordFormat},
};

/// Where a field is read.
#[derive(Debug)]
enum Target {
    /// The record element itself.
    Record,
    /// The first match below the record element.
    Descendant(CompiledSelector),
}

/// What a field takes from the element it is read on.
#[derive(Debug)]
enum FieldSource {
    Text,
    Attribute(String),
}

/// One `--select` of an `--each` run.
#[derive(Debug)]
struct Field {
    name: String,
    target: Target,
    source: FieldSource,
}

/// The selectors of an `--each` run, compiled once and applied to every input.
#[derive(Debug)]
pub struct RecordQuery {
    each: CompiledSelector,
    first: Field,
    rest: Vec<Field>,
}

/// Splits a field into its selector and the attribute of an `@ATTR` suffix.
///
/// The suffix is what follows the last `@`, unless a backslash escapes that `@` or the rest is
/// not an attribute name, as in `a[href$="@x.org"]`.
pub fn split_field(field: &str) -> (&str, Option<&str>) {
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.');
    field
        .rsplit_once('@')
        .filter(|(selector, name)| {
            !selector.ends_with('\\') && !name.is_empty() && name.chars().all(is_name)
        })
        .map_or((field, None), |(selector, name)| (selector, Some(name)))
}

impl Field {
    fn compile(NamedSelector { name, selector }: &NamedSelector) -> Result<Self, Failure> {
        let (selector, attribute) = split_field(selector);
        let on_record = selector.trim().eq_ignore_ascii_case(":scope")
            || (selector.trim().is_empty() && attribute.is_some());
        let target = if on_record {
            Target::Record
        } else {
            Target::Descendant(CompiledSelector::compile(selector).map_err(|e| {
                let context = format_args!("Invalid CSS selector '{selector}' for '{name}'");
                Failure::invalid_selector(selector, context, &e)
            })?)
        };
        let source = attribute
            .map_or(FieldSource::Text, |attribute| FieldSource::Attribute(attribute.to_owned()));
        Ok(Self { name: name.clone(), target, source })
    }
}

impl RecordQuery {
    /// Compiles the record selector and the fields.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Selector`] for the first invalid selector.
    pub fn compile(
        each: &str,
        first: &NamedSelector,
        rest: &[NamedSelector],
    ) -> Result<Self, Failure> {
        let each = CompiledSelector::compile(each).map_err(|e| {
            Failure::invalid_selector(each, format_args!("Invalid CSS selector '{each}'"), &e)
        })?;
        let first = Field::compile(first)?;
        let rest = rest.iter().map(Field::compile).collect::<Result<_, _>>()?;
        Ok(Self { each, first, rest })
    }

    fn fields(&self) -> impl Iterator<Item = &Field> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    fn names(&self) -> Vec<&str> {
        self.fields().map(|field| field.name.as_str()).collect()
    }
}

/// Where the values of one field come from in one document.
#[derive(Debug)]
enum Candidates<'q> {
    Record,
    /// All matches in the document with their positions, in document order. The first one behind a
    /// record is below it if any is, as a subtree is contiguous.
    Document(Vec<(usize, NodeId)>),
    /// A selector that may mean something else in each record.
    PerRecord(&'q CompiledSelector),
}

/// The records of one document.
#[derive(Debug)]
pub struct RecordMatches<'q> {
    page: Parsed,
    records: Vec<NodeId>,
    /// The position of every node in document order.
    positions: HashMap<NodeId, usize>,
    candidates: Vec<Candidates<'q>>,
}

impl RecordMatches<'_> {
    /// The first element below `record` among the `matches` of the document.
    fn first_below(&self, matches: &[(usize, NodeId)], record: NodeId) -> Option<NodeId> {
        let position = *self.positions.get(&record)?;
        let (_, found) =
            matches.get(matches.partition_point(|&(other, _)| other <= position)).copied()?;
        self.page
            .soup
            .document()
            .ancestors(found)
            .any(|ancestor| ancestor == record)
            .then_some(found)
    }
}

/// An `--each` run.
#[derive(Debug)]
pub struct Records<'a> {
    /// The record selector and the fields.
    pub query: &'a RecordQuery,
    /// How records are written.
    pub format: RecordFormat,
    /// Most records per input.
    pub limit: Option<NonZeroUsize>,
    /// How text fields are joined.
    pub style: TextStyle<'a>,
}

impl Records<'_> {
    /// The values of one record, in the order of the fields.
    fn row(&self, found: &RecordMatches<'_>, record: NodeId) -> Vec<Option<String>> {
        let page = &found.page;
        self.query
            .fields()
            .zip(&found.candidates)
            .map(|(field, candidates)| {
                let tag: Option<Tag<'_>> = match candidates {
                    Candidates::Record => Some(page.tag(record)),
                    Candidates::Document(matches) => {
                        found.first_below(matches, record).map(|id| page.tag(id))
                    }
                    Candidates::PerRecord(selector) => page.tag(record).find_compiled(selector),
                };
                tag.and_then(|tag| match &field.source {
                    FieldSource::Text => Some(page.text(&tag, self.style)),
                    FieldSource::Attribute(name) => page.attribute(&tag, name),
                })
            })
            .collect()
    }
}

/// Whether the matches of `selector` depend on the element it is queried in. Only `:scope` makes
/// them; a backslash could spell it and a comment could split it. A false positive only takes the
/// slower path.
fn may_use_scope(selector: &str) -> bool {
    selector.contains('\\')
        || selector.contains("/*")
        || selector.to_ascii_lowercase().contains(":scope")
}

impl<'a> Job for Records<'a> {
    type Found = RecordMatches<'a>;

    fn query(&self, page: Parsed) -> Self::Found {
        let records = select(&page.soup, &self.query.each, self.limit);
        let document = page.soup.document();
        let positions: HashMap<NodeId, usize> = document
            .root()
            .into_iter()
            .flat_map(|root| std::iter::once(root).chain(document.descendants(root)))
            .enumerate()
            .map(|(position, id)| (id, position))
            .collect();
        let candidates = self
            .query
            .fields()
            .map(|field| match &field.target {
                Target::Record => Candidates::Record,
                Target::Descendant(selector) if may_use_scope(selector.source()) => {
                    Candidates::PerRecord(selector)
                }
                Target::Descendant(selector) => Candidates::Document(
                    page.soup
                        .select_compiled(selector)
                        .iter()
                        .filter_map(|tag| {
                            positions.get(&tag.node_id()).map(|&at| (at, tag.node_id()))
                        })
                        .collect(),
                ),
            })
            .collect();
        RecordMatches { page, records, positions, candidates }
    }

    fn found(&self, found: &Self::Found) -> bool {
        !found.records.is_empty()
    }

    fn write_header(&self, writer: &mut dyn Write, context: &OutputContext<'_>) -> io::Result<()> {
        self.format.write_header(writer, &self.query.names(), context)
    }

    fn write(
        &self,
        writer: &mut dyn Write,
        found: &Self::Found,
        context: &OutputContext<'_>,
    ) -> io::Result<()> {
        if context.first_document {
            self.write_header(writer, context)?;
        }
        let rows = found.records.iter().map(|&record| self.row(found, record));
        self.format.write(writer, &self.query.names(), rows, context)
    }
}

#[cfg(test)]
mod tests {
    use scrape_core::Soup;

    use super::*;
    use crate::{document::Reading, input::Markup};

    fn field(selector: &str) -> NamedSelector {
        NamedSelector { name: "f".into(), selector: selector.into() }
    }

    #[test]
    fn test_split_field_takes_only_a_trailing_attribute_name() {
        for (written, expected) in [
            ("a@href", ("a", Some("href"))),
            ("@data-id", ("", Some("data-id"))),
            ("use@xlink:href", ("use", Some("xlink:href"))),
            ("a[x=\"@\"]@title", ("a[x=\"@\"]", Some("title"))),
            ("a[href$=\"@x.org\"]", ("a[href$=\"@x.org\"]", None)),
            (".a\\@b", (".a\\@b", None)),
            ("a@", ("a@", None)),
            ("a", ("a", None)),
        ] {
            assert_eq!(split_field(written), expected, "{written}");
        }
    }

    /// Every record and field must read what a query scoped to the record element finds.
    fn assert_equals_scoped_queries(markup: Markup, text: &str, each: &str, fields: &[&str]) {
        let style = TextStyle { separator: "|", strip: false };
        for selector in fields {
            let query = RecordQuery::compile(each, &field(selector), &[]).unwrap();
            let job = Records {
                query: &query,
                format: RecordFormat::Json { pretty: false },
                limit: None,
                style,
            };
            let found = job.query(Reading::default().prepare(markup.parse(text).unwrap(), None));
            let soup: Soup = markup.parse(text).unwrap();
            let scoped = CompiledSelector::compile(selector).unwrap();
            let expected: Vec<_> = soup
                .select_compiled(&CompiledSelector::compile(each).unwrap())
                .iter()
                .map(|record| vec![record.find_compiled(&scoped).map(|tag| tag.node_id())])
                .collect();
            let actual: Vec<_> = found
                .records
                .iter()
                .map(|&record| {
                    let id = match &found.candidates[0] {
                        Candidates::Document(matches) => found.first_below(matches, record),
                        Candidates::PerRecord(selector) => {
                            found.page.tag(record).find_compiled(selector).map(|t| t.node_id())
                        }
                        Candidates::Record => Some(record),
                    };
                    vec![id]
                })
                .collect();

            assert_eq!(actual, expected, "{each} {selector} in {text}");
        }
    }

    #[test]
    fn test_fields_equal_scoped_queries_on_nested_malformed_and_table_input() {
        let fields = [
            "a",
            "*",
            "div a",
            "li > a",
            "h1 ~ li a",
            "p + p",
            "td:nth-child(2)",
            "tr td",
            ".x",
            "#i",
            "ul:has(a) li",
            "li:not(div li)",
            ":scope > a",
            ":SCOPE a",
            "a:\\-scrape-contains(\"1\")",
        ];
        for text in [
            "<div><a>1</a><div><a class=x>2</a><p><p id=i>3</div></div><a>4</a><div></div>",
            "<ul><li><a>1</a><ul><li><p>x</p><a>2</a></ul><li></ul><h1></h1><li><a>3</a>",
            "<table><tr><td>a<td>1</tr><tr><td>b</table><div><a><div><a>5</a></div></a></div>",
            "<li><template><a>t</a></template></li><div><li><svg><a></a></svg></div></\
             a><p><b><p></b>x",
        ] {
            for each in ["div", "li", "tr", "html", "a", "*"] {
                assert_equals_scoped_queries(Markup::Html, text, each, &fields);
            }
        }
    }

    #[test]
    fn test_fields_equal_scoped_queries_on_xml() {
        let text = "<R><Item><Name>a</Name></Item><Item><Sub><Name>b</Name></Sub></Item><Item/\
                    ><Name>c</Name></R>";

        for each in ["item", "r", "*"] {
            assert_equals_scoped_queries(
                Markup::Xml,
                text,
                each,
                &["name", "sub > name", "item name", ":scope > name"],
            );
        }
    }

    #[test]
    fn test_only_selectors_naming_the_scope_are_queried_per_record() {
        let shared = ["h1 ~ li a", "a@href", "[itemscope] a", ".scope a"];
        let per_record = [":scope > a", ":SCOPE a", ":/**/scope a", ":\\73 cope a"];
        let fields: Vec<_> = shared.iter().chain(&per_record).map(|s| field(s)).collect();
        let query = RecordQuery::compile("li", &field(":scope"), &fields).unwrap();
        let job = Records {
            query: &query,
            format: RecordFormat::Json { pretty: false },
            limit: None,
            style: TextStyle::default(),
        };

        let found = job.query(Reading::default().prepare(Soup::parse("<li></li>"), None));

        let (record, rest) = found.candidates.split_first().unwrap();
        let (documents, scoped) = rest.split_at(shared.len());
        assert!(matches!(record, Candidates::Record));
        assert!(documents.iter().all(|c| matches!(c, Candidates::Document(_))), "{documents:?}");
        assert!(scoped.iter().all(|c| matches!(c, Candidates::PerRecord(_))), "{scoped:?}");
    }
}
