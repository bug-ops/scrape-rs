//! Tests of the parse limits and of piecewise parsing, which count work instead of timing it.

use std::{assert_matches, cell::Cell, fmt::Write};

use html5ever::{
    ParseOpts,
    buffer_queue::BufferQueue,
    interface::TokenizerResult,
    parse_document,
    tendril::{StrTendril, TendrilSink},
    tokenizer::{Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts},
    tree_builder::{TreeBuilder, TreeBuilderOpts},
};

use super::{
    ParseError, ParseResult,
    feed::feed,
    sink::{DocBuilderSink, SinkHandle},
};
use crate::{Soup, SoupConfig, serialize::serialize_node};

/// Parses `html` as a document and returns the result with the elements created, names held and
/// bytes fed.
fn counted(html: &str, config: SoupConfig) -> (ParseResult<()>, (usize, usize, usize)) {
    let sink = feed(DocBuilderSink::new(config, 64, html.len()), html, None);
    let counts = sink.counts();
    (sink.finish_document().map(drop), counts)
}

/// The error of parsing `html` both as a document and as a fragment of `body`.
fn errors(html: &str, config: &SoupConfig) -> [Option<ParseError>; 2] {
    [
        Soup::parse_with_config(html, config.clone()).err(),
        Soup::parse_fragment_with_config(html, "body", config.clone()).err(),
    ]
}

fn attributes(count: usize) -> String {
    (0..count).fold(String::new(), |mut tag, index| {
        let _ = write!(tag, " a{index}");
        tag
    })
}

fn max_attributes(max: usize) -> SoupConfig {
    SoupConfig::builder().max_attributes(max).build()
}

#[test]
fn test_parse_stops_at_the_depth_limit() {
    let html = "<div>".repeat(20_000);
    let (result, (created, _, fed)) = counted(&html, SoupConfig::default());

    assert_matches!(result, Err(ParseError::MaxDepthExceeded { max_depth: 512, line: 1 }));
    assert!(created < 600, "{created} elements created");
    assert!(fed <= 2 * 4096, "{fed} bytes fed");
}

#[test]
fn test_passed_limit_takes_precedence_over_an_earlier_strict_error() {
    let html = format!("</span>\n<p{}>", attributes(3));
    let strict = SoupConfig::builder().max_attributes(2).strict_mode(true).build();

    for error in errors(&html, &strict) {
        assert_matches!(error, Some(ParseError::TooManyAttributes { line: 2, .. }));
    }
}

#[test]
fn test_node_limit_stops_the_parse() {
    let html = (0..200).fold(String::new(), |mut html, i| {
        let _ = write!(html, "<p><b id={i}>\n</p>");
        html
    });
    let config = SoupConfig::builder().max_extra_nodes(1000).build();

    let (result, (created, _, fed)) = counted(&html, config.clone());
    assert_matches!(result, Err(ParseError::TooManyNodes { max_extra_nodes: 1000, .. }));
    assert!(created < 2 * (16 + html.len() / 2 + 1000), "{created} elements created");
    assert!(fed < html.len(), "{fed} bytes fed");

    for error in errors(&html, &config) {
        assert_matches!(error, Some(ParseError::TooManyNodes { line: 2..=201, .. }));
    }
    assert!(Soup::parse_with_config(&html, SoupConfig::default()).is_ok());
}

#[test]
fn test_attribute_data_counts_against_the_node_limit() {
    let value = "v".repeat(64 * 1024);
    let html = format!("<p><b title={value}></p>{}", "<p>x</p>".repeat(200));
    let config = SoupConfig::builder().max_extra_nodes(10_000).build();

    for error in errors(&html, &config) {
        assert_matches!(error, Some(ParseError::TooManyNodes { max_extra_nodes: 10_000, .. }));
    }
}

#[test]
fn test_elements_written_in_the_source_need_no_extra_nodes() {
    let config = SoupConfig::builder().max_extra_nodes(0).build();
    for tag in ["<p>", "<i a b c>x</i>", "<br/>", "<li id=1>", "<a href=/x>y</a>"] {
        let html = tag.repeat(2000);
        assert_eq!(errors(&html, &config).map(|error| error.is_some()), [false, false], "{tag}");
    }
}

#[test]
fn test_tags_over_the_attribute_limit_are_rejected() {
    let over = attributes(5);
    let tags = [
        format!("<p{over}>"),
        format!("<p{over}></p>"),
        format!("<p></p{over}>"),
        format!("<p{over}"),
        format!("<p{over}/>"),
        "<p a=1 b='2' c=\"3\" d e>".to_string(),
        "<p/a/b/c/d/e>".to_string(),
        "<p =a/=b/=c/=d/=e>".to_string(),
        "<p a=\"\"b=\"\"c=\"\"d=\"\"e>".to_string(),
        "<p a=\"<\" b='>' c=\"<x y z>\" d e>".to_string(),
        format!("<p t=\"</>\"{over}>"),
        format!("<p <{over}>"),
        format!("<title></title{over}>"),
        format!("<script></script{over}>"),
        format!("<a></><p{over}>"),
        format!("<<p{over}>"),
        format!("a < b <p{over}>"),
        format!("<!--c--><p{over}>"),
        format!("<svg><![CDATA[]]><p{over}>"),
        format!("<p>\r\n<p{over}>"),
    ];
    for tag in tags {
        for error in errors(&tag, &max_attributes(4)) {
            assert_matches!(
                error,
                Some(ParseError::TooManyAttributes { max_attributes: 4, line: 1 | 2 }),
                "{tag:?}"
            );
        }
    }
}

#[test]
fn test_attribute_limit_holds_after_a_split_line_break() {
    // A CR LF split over two pieces must not hide the tag that follows.
    let max = 8;
    for padding in 0..40 {
        let html = format!("<p>{}\r\n<p{}>", "x".repeat(padding), attributes(max + 1));
        for error in errors(&html, &max_attributes(max)) {
            assert_matches!(error, Some(ParseError::TooManyAttributes { line: 2, .. }));
        }
    }
}

#[test]
fn test_attribute_limit_reports_its_line() {
    let short = format!("<p>\r\n\r<p\n{}>", attributes(3));
    let long = format!("<p>\r\n\r<p data-long={}{}>", "v".repeat(100), attributes(9));

    assert_matches!(
        errors(&short, &max_attributes(2))[0],
        Some(ParseError::TooManyAttributes { line: 4, .. })
    );
    assert_matches!(
        errors(&long, &max_attributes(8))[0],
        Some(ParseError::TooManyAttributes { line: 3, .. })
    );
}

#[test]
fn test_raw_text_does_not_count_at_the_smallest_limits() {
    let code = "a <b && c || d && e && f) x()";
    let accepted = [
        format!("<script>if({code}</script>"),
        format!("<script><!--<script>{code}</script>--></script>"),
        format!("<style>{code}</style>"),
        format!("<title>{code}</title>"),
        format!("<textarea>{code}</textarea>"),
        "<textarea></abcdefghij k l m n o p></textarea>".to_string(),
        format!("<plaintext>{code}"),
    ];
    for max in 0..=3 {
        let config = max_attributes(max);
        for html in &accepted {
            // The padding moves the places where pieces end.
            for padding in 0..16 {
                let html = format!("{}{html}", "x".repeat(padding));
                assert_matches!(errors(&html, &config), [None, None], "max {max}: {html:?}");
            }
        }
        let script = Soup::parse_fragment_with_config(code, "script", config);
        assert!(script.is_ok(), "max {max}: {:?}", script.err());
    }
}

#[test]
fn test_short_tags_over_the_smallest_limits_are_rejected() {
    for max in 0..=3 {
        let over = attributes(max + 1);
        for tag in [format!("<p{over}>"), format!("<p{over}"), format!("<p></p{over}>")] {
            for error in errors(&tag, &max_attributes(max)) {
                assert_matches!(
                    error,
                    Some(ParseError::TooManyAttributes { .. }),
                    "max {max}: {tag:?}"
                );
            }
        }
    }
}

#[test]
fn test_long_tag_is_rejected_before_it_is_read_whole() {
    let html = format!("<p{}>", attributes(50_000));
    let (result, (_, _, fed)) = counted(&html, SoupConfig::default());

    assert_matches!(result, Err(ParseError::TooManyAttributes { max_attributes: 1024, .. }));
    assert!(fed < 16 * 1024, "{fed} bytes fed");
}

#[test]
fn test_attribute_limit_accepts_the_limit_and_look_alikes() {
    let many = attributes(100);
    let uri = "A".repeat(1 << 18);
    let accepted = [
        format!("<p{}>", attributes(4)),
        format!("<p data-long={}{}>", "v".repeat(100), attributes(3)),
        format!("<script>if (a<b {many}) {{}}</script>"),
        format!("<style>a<b {many}</style>"),
        format!("<textarea><p{many}></textarea>"),
        format!("<!-- <p{many}> -->"),
        format!("<!-- </> <p{many} -->"),
        format!("<!doctype x{many}>"),
        format!("<? <p{many}>"),
        format!("<svg><![CDATA[<p{many}>]]></svg>"),
        "<p data-json='{\"<a b c d e f g\": 1, \"h\": [2, 3, 4, 5, 6, 7]}'>".to_string(),
        format!("<img src=\"data:image/png;base64,{uri}\">"),
        format!("x < {many} y"),
    ];
    for html in accepted {
        let [document, fragment] = errors(&html, &max_attributes(4));
        assert!(document.is_none(), "{html:.60}: {document:?}");
        assert!(fragment.is_none(), "{html:.60}: {fragment:?}");
    }
}

#[test]
fn test_text_of_a_cdata_section_is_never_counted_as_a_tag() {
    let many = attributes(100);
    let accepted = [
        format!("<svg><![CDATA[\0<p{many}]]></svg>"),
        format!("<math><![CDATA[\0<p{many}]]></math>"),
        format!("<svg><![CDATA[a\0b<p{many}>\0</p{many}]]></svg>"),
        format!("<svg><![CDATA[]]]\0<p{many}]]]></svg>"),
        format!("<svg><![CDATA[\0<![CDATA[<p{many}]]></svg>"),
        format!("<svg><![CDATA[\0<p{many}"),
    ];
    for html in accepted {
        for padding in 0..16 {
            let html = format!("{}{html}", "x".repeat(padding));
            assert_eq!(errors(&html, &max_attributes(4)).map(|e| e.is_none()), [true, true]);
        }
    }
}

#[test]
fn test_the_attribute_limit_holds_around_a_cdata_section() {
    let over = attributes(5);
    let rejected = [
        format!("<svg><![CDATA[\0]]><g{over}></g></svg>"),
        format!("<svg><![CDATA[\0<p]]><g{over}></g></svg>"),
        format!("<math><![CDATA[]]><g{over}>"),
        // In HTML content this is a bogus comment that ends at the first `>`.
        format!("<![CDATA[\0><p{over}>"),
        format!("<svg></svg><![CDATA[\0><p{over}>"),
        format!("<svg><![CDATB[\0><p{over}>"),
    ];
    for html in rejected {
        for error in errors(&html, &max_attributes(4)) {
            assert_matches!(error, Some(ParseError::TooManyAttributes { .. }), "{html:?}");
        }
    }
}

#[test]
fn test_cdata_sections_do_not_change_which_tags_are_over_the_limit() {
    const PIECES: &[&str] = &[
        "<svg>",
        "</svg>",
        "<math>",
        "<![CDATA[",
        "<![CDATA[",
        "]]>",
        "]",
        ">",
        "\0",
        "<p",
        "<p",
        " ",
        "<!--",
        "-->",
        "x",
    ];
    let max = 4;
    let mut random = Random(0x1d87_2b41_9f3a_7c6b);
    let (mut over, mut within) = (0, 0);
    for case in 0..8000 {
        let mut html = String::from(["<svg>", "<math>", ""][case % 3]);
        for index in 0..random.below(40) {
            // Distinct names, so that both ways of counting agree.
            if random.below(2) == 0 {
                let _ = write!(html, " a{index}");
            } else {
                html.push_str(PIECES[random.below(PIECES.len())]);
            }
        }

        // A tag still open at the end of the input is never emitted, though it counts here.
        html.push('>');

        let result = Soup::parse_with_config(&html, max_attributes(max));
        if most_attributes(&html) > max {
            over += 1;
            assert_matches!(
                result,
                Err(ParseError::TooManyAttributes { .. }),
                "case {case}: {html:?}"
            );
        } else {
            within += 1;
            assert!(result.is_ok(), "case {case}: {:?} {html:?}", result.err());
        }
    }
    assert!(over > 200 && within > 200, "{over} over, {within} within");
}

#[test]
fn test_names_of_closed_elements_are_released() {
    let html = (0..20_000).fold(String::new(), |mut html, i| {
        let _ = write!(html, "<x{i}></x{i}>");
        html
    });
    let (result, (created, held, _)) = counted(&html, SoupConfig::default());

    assert_matches!(result, Ok(()));
    assert!(created > 20_000);
    assert!(held < 2 * 4096, "{held} names held");
}

#[test]
fn test_names_the_tree_builder_refers_to_are_kept() {
    let mut html = String::from("<form><table><template><b><i>");
    for i in 0..10_000 {
        let _ = write!(html, "<x{i}></x{i}>");
    }
    html.push_str("</i></b></template></table></form>");

    for error in errors(&html, &SoupConfig::default()) {
        assert!(error.is_none(), "{error:?}");
    }
}

#[test]
fn test_only_a_leading_byte_order_mark_is_dropped() {
    let text = |html: &str| Soup::parse(html).text();
    let long = "a".repeat(4095);

    assert_eq!(text("\u{feff}<p>\u{feff}x"), "\u{feff}x");
    assert_eq!(text("<p><script></script>\u{feff}x"), "\u{feff}x");
    assert_eq!(text(&format!("<p>{long}\u{feff}b")), format!("{long}\u{feff}b"));
    assert_eq!(text("<p><\u{feff}b"), "<\u{feff}b");
    assert_eq!(Soup::parse_fragment("\u{feff}\u{feff}x").text(), "\u{feff}x");
}

/// Markup pieces that reach the states of the tokenizer that matter for where pieces end.
const BITS: &[&str] = &[
    "<p>",
    "</p>",
    "<b>",
    "</b>",
    "<a href='x<y>z'>",
    "<i class=\"a<b\">",
    "<table>",
    "</table>",
    "<tr>",
    "<td>",
    "<col>",
    "text ",
    "\r",
    "\n",
    "\r\n",
    "é漢😀",
    "&amp;",
    "&#27;",
    "&notit;",
    "&",
    "<",
    ">",
    "/",
    "=",
    "\"",
    "'",
    " ",
    "x",
    "</>",
    "</ p>",
    "<!-- c < d -->",
    "<!--",
    "-->",
    "<!doctype html>",
    "<script>",
    "</script>",
    "</script",
    "<style>x<y</style>",
    "<title>t",
    "</title",
    "<textarea>\n",
    "<svg>",
    "</svg>",
    "<![CDATA[",
    "]]>",
    "<math><mi>",
    "<annotation-xml encoding='text/html'>",
    "<select><option>o",
    "<template>",
    "</template>",
    "<body a=1>",
    "<form>",
    "<li>",
    "<h1>",
    "<br/>",
    "\u{0}",
    "<?pi x?>",
    "<p a",
    "=b",
    " c",
    "\t",
    "<plaintext>",
];

struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 20).unwrap() % bound
    }

    fn document(&mut self, pieces: usize) -> String {
        let mut html = String::new();
        for _ in 0..=self.below(pieces) {
            let bit = BITS[self.below(BITS.len())];
            if bit != "<plaintext>" || self.below(16) == 0 {
                html.push_str(bit);
            }
        }
        html
    }
}

/// Parses `html` in one go, the reference that piecewise parsing must match.
fn parsed_whole(html: &str, config: &SoupConfig) -> Result<String, String> {
    let sink = DocBuilderSink::new(config.clone(), 64, html.len());
    let sink = parse_document(sink, ParseOpts::default())
        .from_utf8()
        .read_from(&mut html.as_bytes())
        .unwrap();
    rendered(sink)
}

fn rendered(sink: DocBuilderSink) -> Result<String, String> {
    let document = sink.finish_document().map_err(|error| error.to_string())?;
    let mut html = String::new();
    if let Some(root) = document.root() {
        serialize_node(&document, root, &mut html);
    }
    Ok(html)
}

#[test]
fn test_parsing_in_pieces_builds_the_same_document() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for case in 0..1200 {
        let html = random.document(if case % 200 == 0 { 3000 } else { 40 });
        // A small limit makes short pieces; strict mode compares the first error.
        let config = SoupConfig::builder()
            .max_attributes(if case % 2 == 0 { 64 } else { 100_000 })
            .include_comments(case % 3 == 0)
            .strict_mode(case % 5 == 0)
            .build();
        let pieces = feed(DocBuilderSink::new(config.clone(), 64, html.len()), &html, None);
        let pieces = rendered(pieces);
        // Only piecewise parsing counts the repeated names of a long tag, so results may differ.
        if pieces.as_ref().is_err_and(|error| error.contains("attributes on a tag")) {
            continue;
        }
        assert_eq!(pieces, parsed_whole(&html, &config), "case {case}: {html:?}");
    }
}

/// Passes tokens to a tree builder and records the most attributes on one tag.
struct MostAttributes {
    tree: TreeBuilder<SinkHandle, DocBuilderSink>,
    most: Cell<usize>,
}

impl TokenSink for MostAttributes {
    type Handle = SinkHandle;

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<SinkHandle> {
        if let Token::TagToken(tag) = &token {
            self.most.set(self.most.get().max(tag.attrs.len()));
        }
        self.tree.process_token(token, line)
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.tree.adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// The most attributes on one tag of `html` when it is tokenized in one go.
fn most_attributes(html: &str) -> usize {
    let sink = DocBuilderSink::new(SoupConfig::default(), 64, html.len());
    let tree = TreeBuilder::new(sink, TreeBuilderOpts::default());
    let tokenizer =
        Tokenizer::new(MostAttributes { tree, most: Cell::new(0) }, TokenizerOpts::default());
    let queue = BufferQueue::default();
    queue.push_back(StrTendril::from_slice(html));
    while !matches!(tokenizer.feed(&queue), TokenizerResult::Done) {}
    tokenizer.sink.most.get()
}

#[test]
fn test_no_tag_over_the_attribute_limit_gets_through() {
    const SHORT: &[&str] =
        &["a", "b", " ", " c", " d", "/", "=", "\"", "'", "<", "</>", "\r", "\n", ">"];
    // Few quotes and no `>`, so that tags grow past 20 attributes.
    const LONG: &[&str] =
        &["a", " b", " c", " d", " e", " f", "/g", "=h", " i=\"<a>\"", " <", "\r", "\n"];
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    let mut over = 0;
    for case in 0..8000 {
        // Both below and above the length of a tag that need not end a piece.
        let (max, bits) = [(4, SHORT), (20, LONG)][case % 2];
        let mut html = random.document(12);
        html.push_str("<p");
        for index in 0..random.below(6 * max) {
            let bit = bits[random.below(bits.len())];
            html.push_str(bit);
            // Most names differ, so that tags hold many distinct attributes.
            if bit.ends_with(|end: char| end.is_ascii_alphabetic()) && random.below(8) > 0 {
                let _ = write!(html, "{index}");
            }
        }
        html.push_str(&random.document(8));

        if most_attributes(&html) > max {
            over += 1;
            let result = Soup::parse_with_config(&html, max_attributes(max));
            assert_matches!(
                result,
                Err(ParseError::TooManyAttributes { .. }),
                "case {case}: {html:?}"
            );
        }
    }
    assert!(over > 200, "only {over} cases had a tag over the limit");
}
