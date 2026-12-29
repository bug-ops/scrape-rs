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
    decode_unambiguous(&raw).unwrap_or_else(|| tokenize(&raw))
}

/// Decodes the values common enough to be worth not tokenizing: every `&` is written as `&amp;`
/// or cannot start a reference. `None` for anything else.
fn decode_unambiguous(raw: &str) -> Option<String> {
    if raw.contains(['\r', '\0']) {
        return None;
    }
    let mut parts = raw.split('&');
    let mut decoded = String::with_capacity(raw.len());
    decoded.push_str(parts.next()?);
    for part in parts {
        decoded.push('&');
        if let Some(rest) = part.strip_prefix("amp;") {
            decoded.push_str(rest);
        } else if is_literal_ampersand(part) {
            decoded.push_str(part);
        } else {
            return None;
        }
    }
    Some(decoded)
}

/// Whether an `&` followed by `rest`, which ends at the next `&`, stands for itself in an
/// attribute value.
fn is_literal_ampersand(rest: &str) -> bool {
    let after_name = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
    // A reference without its semicolon is not decoded in an attribute when `=` follows.
    after_name.starts_with('=') || (after_name.len() == rest.len() && !rest.starts_with('#'))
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

    fn assert_agrees_with_tokenizer(raw: &str) {
        assert_eq!(decode(raw.to_string()), tokenize(raw), "{raw:?}");
    }

    #[test]
    fn test_decode_without_tokenizer_agrees_with_it() {
        for raw in [
            "&amp;",
            "?a=1&amp;b=2&amp;c=3",
            "[&_p]:mt-0",
            "/p?id=1&page=2",
            "&amp;amp; &amp;lt;",
            "&amp;copy=1",
        ] {
            assert!(decode_unambiguous(raw).is_some(), "{raw:?}");
            assert_agrees_with_tokenizer(raw);
        }
        for raw in ["&amp;lt;", "&amp;&amp;#65;", "\"&amp;\" é"] {
            assert_agrees_with_tokenizer(raw);
        }
    }

    #[test]
    fn test_decode_agrees_with_tokenizer_on_short_values() {
        let mut values = vec![String::new()];
        let mut shorter = 0;
        for _ in 0..5 {
            let end = values.len();
            for index in shorter..end {
                for c in "&#;=a1 ".chars() {
                    values.push(format!("{}{c}", values[index]));
                }
            }
            shorter = end;
        }

        for raw in &values {
            assert_agrees_with_tokenizer(raw);
        }
    }

    #[test]
    fn test_decode_agrees_with_tokenizer_on_named_references() {
        for name in
            ["amp", "lt", "gt", "quot", "copy", "not", "notin", "para", "reg", "AMP", "nbsp", "x"]
        {
            for tail in ["", ";", "=", ";=", "a", "1", " ", "&", "_", "é", "\""] {
                let reference = format!("&{name}{tail}");
                assert_agrees_with_tokenizer(&reference);
                assert_agrees_with_tokenizer(&format!("?a=1&b=2{reference}"));
            }
        }
    }

    #[test]
    fn test_decode_reverses_encode() {
        for value in ["", "A &lt; B", "?a=1&copy=2", "a\r\nb", "\"'<>&"] {
            assert_eq!(decode(encode(value).into_owned()), value, "{value:?}");
        }
    }
}
