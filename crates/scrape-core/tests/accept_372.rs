//! Acceptance tests for #372 in core: elements can be detached, edited and applied.

#![cfg(feature = "streaming")]
#![expect(clippy::expect_used, reason = "test helpers fail by panicking")]

use std::sync::{Arc, Mutex};

use scrape_core::{
    ContentType, Error, StreamingElement, StreamingSoup, streaming::DetachedElement,
};

type Direct = fn(&mut StreamingElement<'_, '_, '_>) -> Result<(), Error>;
type Detached = fn(&mut DetachedElement) -> Result<(), Error>;

const INPUT: &str = "<div><a href=\"/x?a=1&amp;b=2\" id=k>in<b>ner</b></a>tail</div>";

fn rewrite(
    handler: impl FnMut(&mut StreamingElement<'_, '_, '_>) -> Result<(), Error> + Send + 'static,
) -> String {
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&out);
    let mut soup = StreamingSoup::new();
    soup.on_element("a", handler).expect("selector");
    let mut processor =
        soup.start_with_output(move |chunk| sink.lock().expect("sink").extend_from_slice(chunk));
    processor.write(INPUT.as_bytes()).expect("write");
    processor.end().expect("end");
    let bytes = out.lock().expect("sink").clone();
    String::from_utf8(bytes).expect("utf-8")
}

fn assert_same_output(direct: Direct, detached: Detached) {
    let expected = rewrite(direct);
    let actual = rewrite(move |el| {
        let mut copy = el.detach();
        detached(&mut copy)?;
        el.apply(copy)
    });
    assert_eq!(actual, expected);
}

#[test]
fn test_applied_edits_equal_direct_edits() {
    assert_same_output(
        |el| {
            el.set_attribute("rel", "a&b\"")?;
            el.remove_attribute("id");
            el.before("<1>", ContentType::Text);
            el.before("<i>2</i>", ContentType::Html);
            el.after("3", ContentType::Text);
            el.after("4", ContentType::Text);
            el.prepend("5", ContentType::Text);
            el.append("6", ContentType::Text);
            Ok(())
        },
        |el| {
            el.set_attribute("rel", "a&b\"")?;
            el.remove_attribute("id");
            el.before("<1>", ContentType::Text);
            el.before("<i>2</i>", ContentType::Html);
            el.after("3", ContentType::Text);
            el.after("4", ContentType::Text);
            el.prepend("5", ContentType::Text);
            el.append("6", ContentType::Text);
            Ok(())
        },
    );
}

#[test]
fn test_applied_content_replacements_equal_direct_ones() {
    assert_same_output(
        |el| {
            el.set_inner_content("<new>", ContentType::Text);
            Ok(())
        },
        |el| {
            el.set_inner_content("<new>", ContentType::Text);
            Ok(())
        },
    );
    assert_same_output(
        |el| {
            el.replace("<p>r</p>", ContentType::Html);
            Ok(())
        },
        |el| {
            el.replace("<p>r</p>", ContentType::Html);
            Ok(())
        },
    );
    assert_same_output(
        |el| {
            el.remove();
            Ok(())
        },
        |el| {
            el.remove();
            Ok(())
        },
    );
    assert_same_output(
        |el| {
            el.remove_and_keep_content();
            Ok(())
        },
        |el| {
            el.remove_and_keep_content();
            Ok(())
        },
    );
}

#[test]
fn test_detached_element_reads_reflect_earlier_edits() {
    fn assert_owned<T: Send + 'static>() {}
    assert_owned::<DetachedElement>();

    rewrite(|el| {
        let mut copy = el.detach();
        assert_eq!(copy.tag_name(), "a");
        assert_eq!(copy.get_attribute("href").as_deref(), Some("/x?a=1&b=2"));
        copy.set_attribute("href", "/y")?;
        assert_eq!(copy.get_attribute("href").as_deref(), Some("/y"));
        copy.remove_attribute("id");
        assert!(!copy.has_attribute("id"));
        let names: Vec<String> = copy.attributes().map(|(name, _)| name).collect();
        assert_eq!(names, ["href"]);
        Ok(())
    });
}
