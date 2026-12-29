//! Acceptance tests for #405, #412, #413 and the streaming half of #429.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{Arc, Mutex};

use scrape_core::{Soup, StreamingSoup};

const VALUES: &str = r#"<a href="/s?q=1&amp;p=2" title="&lt;x&gt; &#233; &#x41;" data-u="&copy 2 &ampx=1" data-q='say "hi" &quot;x&quot;' data-p="plain">l</a>"#;

const NAMES: &[&str] = &["href", "title", "data-u", "data-q", "data-p"];

fn rewrite(streaming: StreamingSoup, html: &str) -> String {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let mut processor = streaming
        .start_with_output(move |bytes| sink.lock().expect("lock").extend_from_slice(bytes));
    processor.write(html.as_bytes()).expect("write");
    processor.end().expect("end");
    let bytes = output.lock().expect("lock").clone();
    String::from_utf8(bytes).expect("utf-8")
}

fn dom_values(html: &str) -> Vec<String> {
    let soup = Soup::parse(html);
    let a = soup.find("a").expect("valid").expect("a");
    NAMES.iter().map(|name| a.get(name).expect(name).to_string()).collect()
}

#[test]
fn test_get_attribute_and_attributes_decode_like_the_dom() {
    type Seen = Arc<Mutex<(Vec<String>, Vec<(String, String)>)>>;
    let seen = Seen::default();
    let sink = Arc::clone(&seen);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_element("a", move |el| {
            let mut seen = sink.lock().expect("lock");
            seen.0 = NAMES.iter().map(|n| el.get_attribute(n).expect("present")).collect();
            seen.1 = el.attributes().collect();
            drop(seen);
            Ok(())
        })
        .expect("selector");

    rewrite(streaming, VALUES);

    let expected = dom_values(VALUES);
    let seen = seen.lock().expect("lock");
    assert_eq!(seen.0, expected);
    let pairs: Vec<(String, String)> =
        NAMES.iter().map(|n| (*n).to_string()).zip(expected).collect();
    assert_eq!(seen.1, pairs);
}

#[test]
fn test_set_attribute_of_the_read_value_keeps_the_document() {
    let mut streaming = StreamingSoup::new();
    streaming
        .on_element("a", |el| {
            for name in NAMES {
                let value = el.get_attribute(name).expect("present");
                el.set_attribute(name, &value)?;
            }
            Ok(())
        })
        .expect("selector");

    let written = rewrite(streaming, VALUES);

    assert_eq!(dom_values(&written), dom_values(VALUES), "{written}");
}

#[test]
fn test_set_attribute_escapes_the_ampersand() {
    for value in ["A &lt; B", "?a=1&copy=2", "&amp;", "a & b \"c\""] {
        let mut streaming = StreamingSoup::new();
        streaming.on_element("a", move |el| el.set_attribute("title", value)).expect("selector");

        let written = rewrite(streaming, "<a>x</a>");
        let soup = Soup::parse(&written);
        let a = soup.find("a").expect("valid").expect("a");

        assert_eq!(a.get("title"), Some(value), "{written}");
    }
}

fn end_tags(selector: &str, html: &str) -> Vec<String> {
    let names = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&names);
    let mut streaming = StreamingSoup::new();
    streaming
        .on_end_tag(selector, move |end| {
            sink.lock().expect("lock").push(end.tag_name().to_owned());
            Ok(())
        })
        .expect("selector");

    rewrite(streaming, html);
    let names = names.lock().expect("lock");
    names.clone()
}

#[test]
fn test_on_end_tag_skips_implicitly_closed_elements() {
    assert_eq!(end_tags("li", "<ul><li>a<li>b</ul>"), Vec::<String>::new());
    assert_eq!(end_tags("li", "<ul><li>a<li>b</li></ul>"), ["li"]);
    assert_eq!(end_tags("LI", "<ul><LI>a</Li></ul>"), ["li"]);
}
