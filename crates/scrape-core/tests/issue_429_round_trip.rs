//! Round-trip tests of #429: what a serializer writes parses back to the same document.
//!
//! The fixtures leave out what HTML itself does not round-trip: `<pre>` or `<textarea>` starting
//! with a blank line, nested `form`, `plaintext` and carriage returns written as references.

#![expect(clippy::unwrap_used, reason = "tests abort on a broken fixture")]

use scrape_core::{NodeKind, Soup, SoupConfig};

const FIXTURES: &[(&str, &str)] = &[
    (
        "script",
        "<head><script>if (a && b < c) { x(\"<p></p>\", '&amp;'); }</script></head><p>a</p>",
    ),
    ("script comment", "<script><!--<script></script>--></script><p>a</p>"),
    ("style", "<style>a > b::after { content: '&lt;&'; }</style><div>x</div>"),
    (
        "noscript",
        "<head><noscript><link href=a></noscript></head><body><noscript><p>a&amp;b</p></noscript>",
    ),
    (
        "other raw text",
        "<body><iframe>a&amp;<b></iframe><xmp><i></i></xmp><noembed>&lt;</noembed></body>",
    ),
    (
        "escapable raw text",
        "<title>a &lt;/title&gt; &amp; b</title><textarea>&lt;/textarea&gt;</textarea>",
    ),
    (
        "svg",
        "<svg viewBox='0 0 1 \
         1'><style>a&gt;b</style><script>a&lt;b</script><foreignObject><p>x</p></foreignObject></\
         svg>",
    ),
    (
        "namespaced attributes",
        "<svg xmlns:xlink='http://www.w3.org/1999/xlink' xml:lang=en><use xlink:href=\"#a\" \
         xlink:title='t' href=b></use></svg>",
    ),
    ("cdata", "<svg><![CDATA[a<b&c]]></svg>"),
    (
        "mathml",
        "<math><mi definitionurl=x>y</mi><annotation-xml \
         encoding=text/html><p>z</p></annotation-xml></math>",
    ),
    (
        "character references",
        "<a title='\"q\" &amp; &lt;x&gt; &#233;&nbsp;&#10;' href='/s?q=1&amp;p=2&copy=3' \
         data-a='&copy 2 &ampx'>&amp;copy &lt; &gt; &#x41;&nbsp;</a>",
    ),
    (
        "attribute forms",
        "<input z=1 b=2 a disabled value='' data-q='say \"hi\"'><br></br><img src=a>",
    ),
    (
        "template",
        "<template><tr><td>&lt;</td></tr></template><table><template><p>x</p></template></table>",
    ),
    (
        "empty and nested templates",
        "<template></template><template><template><br></template>a</template><p>b</p>",
    ),
    ("comments", "<!--a--><html><!--b--><body><p>x<!--c-->y</p></body><!--d--></html><!--e-->"),
    ("foster parenting", "<table>a &amp; b<tr><td>c</td></tr></table>"),
];

fn config() -> SoupConfig {
    SoupConfig::builder().include_comments(true).build()
}

fn parse(html: &str) -> Soup {
    Soup::parse_with_config(html, config()).unwrap()
}

/// Every node in document order with its depth; `NodeKind` covers namespaces and attribute order.
fn tree(soup: &Soup) -> Vec<(usize, NodeKind)> {
    let doc = soup.document();
    let root = doc.root().unwrap();
    std::iter::once(root)
        .chain(doc.descendants(root))
        .map(|id| (doc.ancestors(id).count(), doc.get(id).unwrap().kind().clone()))
        .collect()
}

#[test]
fn test_dom_output_parses_back_to_the_same_tree() {
    for (name, source) in FIXTURES {
        let original = parse(source);
        let written = original.to_html();
        let reparsed = parse(&written);

        assert_eq!(tree(&reparsed), tree(&original), "{name}: {written}");
        // Template contents are outside the tree, so only the bytes can show a difference.
        assert_eq!(reparsed.to_html(), written, "{name}");
        assert_eq!(parse(source).to_html(), written, "{name}: not stable between runs");
    }
}

#[cfg(feature = "streaming")]
mod streaming {
    use std::sync::{Arc, Mutex};

    use scrape_core::StreamingSoup;

    use super::*;

    /// Rewrites every attribute with the value read from it, so each tag is serialized anew.
    fn rewrite(html: &str) -> String {
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let mut streaming = StreamingSoup::new();
        streaming
            .on_element("*", |element| {
                let attributes: Vec<_> = element.attributes().collect();
                for (name, value) in attributes {
                    element.set_attribute(&name, &value)?;
                }
                Ok(())
            })
            .unwrap();
        let mut processor =
            streaming.start_with_output(move |bytes| sink.lock().unwrap().extend_from_slice(bytes));
        processor.write(html.as_bytes()).unwrap();
        processor.end().unwrap();
        let bytes = output.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn test_streaming_output_parses_back_to_the_same_tree() {
        for (name, source) in FIXTURES {
            // The DOM writes a different spelling of the same document, so both are inputs.
            for input in [(*source).to_string(), parse(source).to_html()] {
                let written = rewrite(&input);

                assert_eq!(tree(&parse(&written)), tree(&parse(&input)), "{name}: {written}");
                assert_eq!(parse(&written).to_html(), parse(&input).to_html(), "{name}");
                assert_eq!(rewrite(&written), written, "{name}: not stable");
            }
        }
    }
}
