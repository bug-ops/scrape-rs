//! Regression tests for #322: whitespace inside one text run survives tokenizer chunking.

#![expect(clippy::unwrap_used, reason = "a test aborts on a broken fixture")]

use std::time::{Duration, Instant};

use scrape_core::{Soup, SoupConfig};

fn parse(html: &str, preserve_whitespace: bool) -> Soup {
    let config = SoupConfig::builder().preserve_whitespace(preserve_whitespace).build();
    Soup::parse_with_config(html, config).unwrap()
}

fn text_of(soup: &Soup, selector: &str) -> String {
    soup.find(selector).unwrap().unwrap().text()
}

#[test]
fn test_whitespace_around_character_references_is_kept() {
    let cases = [
        ("<p>a &amp; b</p>", "a & b"),
        ("<p>&lt; &gt;</p>", "< >"),
        ("<p> &amp;</p>", " &"),
        ("<p>a&lt; &gt;b</p>", "a< >b"),
        ("<p>a&nbsp; </p>", "a\u{a0} "),
    ];
    for preserve in [false, true] {
        for (html, expected) in cases {
            assert_eq!(text_of(&parse(html, preserve), "p"), expected, "{html} {preserve}");
        }
    }
}

#[test]
fn test_crlf_between_words_is_kept() {
    for preserve in [false, true] {
        for html in ["<p>Hello\r\nWorld</p>", "<p>Hello\rWorld</p>", "<p>Hello\nWorld</p>"] {
            assert_eq!(text_of(&parse(html, preserve), "p"), "Hello\nWorld", "{html:?} {preserve}");
        }
        assert_eq!(text_of(&parse("<p>\r\nHello\r\n</p>", preserve), "p"), "\nHello\n");
    }
}

#[test]
fn test_foster_parented_text_keeps_its_whitespace() {
    for preserve in [false, true] {
        let soup = parse("<table> &amp; x\r\ny<tr><td>a &amp; b</td></tr></table>", preserve);

        assert_eq!(text_of(&soup, "td"), "a & b");
        assert!(soup.text().contains(" & x\ny"), "{:?}", soup.text());
    }
}

#[test]
fn test_fragment_text_keeps_its_whitespace() {
    for preserve in [false, true] {
        let config = SoupConfig::builder().preserve_whitespace(preserve).build();
        for (html, expected) in [(" &lt;\r\nb ", " <\nb "), ("<p> &amp; </p>", " & ")] {
            let soup = Soup::parse_fragment_with_config(html, "body", config.clone()).unwrap();

            assert_eq!(soup.text(), expected, "{html:?} {preserve}");
        }
    }
}

#[test]
fn test_whitespace_only_text_is_still_dropped_by_default() {
    let soup =
        parse("<div>\r\n  <p>x</p> \n <!--c--> <p>y</p>\n<table> <tr> </tr> </table></div>", false);

    assert_eq!(text_of(&soup, "div"), "xy");
    assert_eq!(soup.find("div").unwrap().unwrap().children().count(), 3);
}

/// Parses runs of `length` line breaks in every position and returns the time taken.
fn time_line_break_runs(length: usize) -> Duration {
    let breaks = "\n".repeat(length);
    let cases = [
        (format!("<div>{breaks}</div>"), false, 0),
        (format!("<div>{breaks}x</div>"), false, length + 1),
        (format!("<div>x{breaks}</div>"), false, length + 1),
        (format!("<div>{}</div>", "\r".repeat(length)), false, 0),
        (format!("<table>{breaks}x</table>"), false, length + 1),
        (format!("<div>{breaks}</div>"), true, length),
    ];

    let started = Instant::now();
    for (html, preserve, expected) in cases {
        assert_eq!(parse(&html, preserve).text().len(), expected);
    }
    started.elapsed()
}

/// Compares two sizes instead of using a deadline, which fails on a loaded machine: eight times the
/// input costs about eight times when linear and sixty-four times when quadratic.
#[test]
fn test_long_line_break_runs_parse_in_linear_time() {
    let (mut small, mut large) = (Duration::MAX, Duration::MAX);
    for _ in 0..3 {
        small = small.min(time_line_break_runs(25_000));
        large = large.min(time_line_break_runs(200_000));
    }

    assert!(large < small * 24 + Duration::from_millis(50), "{small:?} -> {large:?}");
}

#[test]
fn test_text_does_not_depend_on_include_comments() {
    for (html, expected) in [
        ("<p><b>x</b> <!--c-->y</p>", "xy"),
        ("<p>a<!--c-->\n</p>", "a"),
        ("<p>a<!--c--> &amp;</p>", "a &"),
        ("<p>a <!--c-->b</p>", "a b"),
        ("<p> <!--c-->y</p>", "y"),
        ("<p>a<!--c--> <!--d-->b</p>", "ab"),
        ("<table><tr> <!--c-->y</tr></table>", "y"),
    ] {
        for include_comments in [false, true] {
            let config = SoupConfig::builder().include_comments(include_comments).build();
            let soup = Soup::parse_with_config(html, config).unwrap();

            assert_eq!(soup.text(), expected, "{html:?} {include_comments}");
        }
    }
}

#[test]
fn test_held_whitespace_is_dropped_when_a_node_takes_its_place() {
    assert_eq!(text_of(&parse("<p> <b>x</b>y</p>", false), "p"), "xy");
    assert_eq!(text_of(&parse("<div> <table><b>x</b>y</table></div>", false), "div"), "xy");
}

#[test]
fn test_fragment_of_excluded_comment_has_no_root() {
    assert!(Soup::parse_fragment("<!--c-->").root().is_none());
}

#[test]
fn test_foster_parented_text_keeps_the_space_before_its_table() {
    let cases = [
        "<div><b>x</b> <table><tr><td>t</td></tr>y</table></div>",
        "<div><b>x</b> <table>y<tr><td>t</td></tr></table></div>",
        "<div>x <table>y<tr><td>t</td></tr></table></div>",
        "<div><b>x</b> <table><tr> <td>t</td></tr>y</table></div>",
    ];
    for html in cases {
        for preserve in [false, true] {
            let text = text_of(&parse(html, preserve), "div");

            assert!(text.starts_with("x y"), "{html} {preserve}: {text:?}");
        }
    }
}
