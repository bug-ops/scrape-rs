//! Acceptance tests for #351, #374, #375, #377, #411 and #429 on the DOM.

#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use scrape_core::{Error, ParseError, Soup, Tag};

fn first<'a>(soup: &'a Soup, selector: &str) -> Tag<'a> {
    soup.find(selector).expect("valid selector").expect(selector)
}

#[test]
fn test_outer_html_keeps_attributes_in_source_order() {
    let source = r#"<a id="1" class="c" href="/x" title="t" data-a="1" data-b="2">x</a>"#;

    for _ in 0..8 {
        let soup = Soup::parse(source);
        assert_eq!(first(&soup, "a").outer_html(), source);
        assert!(soup.to_html().contains(source), "{}", soup.to_html());
    }
}

/// Also covers attributes merged from a second `<body>` tag: they follow the first ones.
#[test]
fn test_outer_html_appends_merged_body_attributes_in_order() {
    let soup = Soup::parse("<body z=1 a=2><body m=3 a=ignored b=4>");

    assert!(soup.to_html().contains(r#"<body z="1" a="2" m="3" b="4">"#), "{}", soup.to_html());
}

#[test]
fn test_to_html_writes_script_and_style_verbatim() {
    let source = r#"<script>if (a && b < c) { x("<p>"); }</script><style>a > b {}</style>"#;

    let html = Soup::parse(source).to_html();

    assert!(html.contains(source), "{html}");
}

#[test]
fn test_outer_html_writes_raw_text_elements_verbatim() {
    for name in ["script", "style", "xmp", "iframe", "noembed", "noframes", "noscript"] {
        let source = format!("<{name}>a && <b> 'c' &amp; d</{name}>");
        let soup = Soup::parse(&format!("<body><div>{source}</div>"));

        assert_eq!(first(&soup, "div").inner_html(), source, "{name}");
    }
}

#[test]
fn test_to_html_writes_plaintext_verbatim() {
    let html = Soup::parse("<body><plaintext>a && <b>").to_html();

    assert!(html.contains("<plaintext>a && <b>"), "{html}");
}

#[test]
fn test_outer_html_still_escapes_svg_style_and_ordinary_text() {
    let soup = Soup::parse("<svg><style>a&gt;b</style></svg><p>a&gt;b</p>");

    assert_eq!(first(&soup, "svg style").outer_html(), "<style>a&gt;b</style>");
    assert_eq!(first(&soup, "p").outer_html(), "<p>a&gt;b</p>");
}

#[test]
fn test_get_namespaced_attribute_by_its_source_name() {
    let soup = Soup::parse(r##"<svg xml:lang="en"><use xlink:href="#a"></use></svg>"##);
    let tag = first(&soup, "use");

    assert_eq!(tag.get("xlink:href"), Some("#a"));
    assert_eq!(first(&soup, "svg").get("xml:lang"), Some("en"));
    assert_eq!(soup.find_all(r"[xlink\:href]").expect("valid").len(), 1);
    assert_eq!(tag.outer_html(), r##"<use xlink:href="#a"></use>"##);
}

#[test]
fn test_title_ignores_svg_titles() {
    let soup = Soup::parse("<svg><title>icon</title></svg><title>Real</title>");
    assert_eq!(soup.title(), Some("Real".into()));

    assert_eq!(Soup::parse("<body><svg><title>icon</title></svg></body>").title(), None);
}

#[test]
fn test_from_file_reports_a_parse_failure() {
    let path = std::env::temp_dir().join(format!("scrape-accept-377-{}.html", std::process::id()));
    std::fs::write(&path, "<div>".repeat(600) + "x").expect("write");

    let result = Soup::from_file(&path);
    std::fs::remove_file(&path).expect("remove");

    assert!(
        matches!(result, Err(Error::Parse(ParseError::MaxDepthExceeded { max_depth: 512, .. }))),
        "{:?}",
        result.map(|soup| soup.root().is_some())
    );
}

/// Name, sorted attributes and text of every element in document order.
fn tree(soup: &Soup) -> Vec<String> {
    let Some(root) = soup.root() else { return Vec::new() };
    std::iter::once(root)
        .chain(root.descendants())
        .map(|tag| {
            let mut attrs: Vec<String> = tag
                .attrs()
                .into_iter()
                .flatten()
                .map(|(name, value)| format!("{name}={value:?}"))
                .collect();
            attrs.sort();
            format!("{:?} {attrs:?} {:?}", tag.name(), tag.text())
        })
        .collect()
}

const ROUND_TRIP: &[&str] = &[
    "<script>if (a && b < c) { x(\"<p>\"); }</script><p>a</p>",
    "<style>a > b::after { content: '&'; }</style>",
    "<body><noscript><p>a&amp;b</p></noscript></body>",
    "<body><iframe>a&amp;<b></iframe><xmp><i></xmp><noembed>&lt;</noembed></body>",
    "<svg><style>a&gt;b</style><use xlink:href=\"#a\" xml:lang=en></use></svg>",
    "<math><mi definitionurl=x>y</mi></math>",
    "<a title='\"q\" &amp; &lt;x&gt; &#233;&nbsp;' href='/s?q=1&amp;p=2' b a c>&amp;copy &lt;</a>",
];

#[test]
fn test_to_html_round_trips_to_the_same_tree() {
    for source in ROUND_TRIP {
        let original = Soup::parse(source);
        let written = original.to_html();
        let reparsed = Soup::parse(&written);

        assert_eq!(tree(&reparsed), tree(&original), "{source} -> {written}");
        assert_eq!(reparsed.to_html(), written, "{source}");
        assert_eq!(Soup::parse(source).to_html(), written, "not stable between runs: {source}");
    }
}
