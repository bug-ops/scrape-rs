//! Translation between attribute values as written in the source, which is what `lol_html` holds,
//! and the decoded values the DOM parser produces.

use std::{borrow::Cow, cell::Cell};

use html5ever::{
    tendril::StrTendril,
    tokenizer::{BufferQueue, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts},
};

/// Keeps the value of the last attribute of the last tag.
#[derive(Default)]
struct ValueSink(Cell<StrTendril>);

impl TokenSink for ValueSink {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        if let Token::TagToken(mut tag) = token
            && let Some(attribute) = tag.attrs.pop()
        {
            self.0.set(attribute.value);
        }
        TokenSinkResult::Continue
    }
}

/// Reads a raw value as the HTML parser does: character references, line breaks and NUL.
///
/// The value goes through html5ever's own tokenizer, because the rules for references without a
/// semicolon are specific to attributes.
pub(super) fn decode(raw: String) -> String {
    if !raw.contains(['&', '\r', '\0']) {
        return raw;
    }
    // The common case, and `&amp;` with its semicolon needs no context to be read.
    if !raw.contains(['\r', '\0']) && raw.split('&').skip(1).all(|rest| rest.starts_with("amp;")) {
        return raw.replace("&amp;", "&");
    }
    tokenize(&raw)
}

fn tokenize(raw: &str) -> String {
    let tokenizer = Tokenizer::new(ValueSink::default(), TokenizerOpts::default());
    let input = BufferQueue::default();
    // The source may have used another quote style, so the value can contain the delimiter.
    input.push_back(format!("<a v=\"{}\">", raw.replace('"', "&quot;")).into());
    // A sink that never pauses the tokenizer always consumes the whole input.
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.take().to_string()
}

/// Writes a value so that the parser reads it back unchanged; `lol_html` escapes only the quote.
pub(super) fn encode(value: &str) -> Cow<'_, str> {
    if !value.contains(['&', '\r']) {
        return Cow::Borrowed(value);
    }
    // A literal carriage return would be read as a line feed.
    Cow::Owned(value.replace('&', "&amp;").replace('\r', "&#13;"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_follows_the_attribute_rules() {
        for (raw, decoded) in [
            ("plain", "plain"),
            ("a&amp;b", "a&b"),
            ("&amp;amp;", "&amp;"),
            ("&amp;&lt;", "&<"),
            ("&amp;\r\n", "&\n"),
            ("&lt;x&gt; &#233; &#x41;", "<x> é A"),
            ("&copy 2 &ampx=1 &amp=2", "© 2 &ampx=1 &amp=2"),
            (r#"say "hi" &quot;x&quot;"#, r#"say "hi" "x""#),
            ("a &", "a &"),
            ("a\r\nb\rc", "a\nb\nc"),
            ("a\0b", "a\u{fffd}b"),
        ] {
            assert_eq!(decode(raw.to_string()), decoded, "{raw:?}");
        }
    }

    #[test]
    fn test_decode_without_tokenizer_agrees_with_it() {
        for raw in
            ["&amp;", "?a=1&amp;b=2&amp;c=3", "&amp;amp; &amp;lt;", "&amp;&amp;#65;", "\"&amp;\" é"]
        {
            assert_eq!(decode(raw.to_string()), tokenize(raw), "{raw:?}");
        }
    }

    #[test]
    fn test_decode_reverses_encode() {
        for value in ["", "A &lt; B", "?a=1&copy=2", "a\r\nb", "\"'<>&"] {
            assert_eq!(decode(encode(value).into_owned()), value, "{value:?}");
        }
    }
}
