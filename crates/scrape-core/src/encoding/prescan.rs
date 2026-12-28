//! The `meta` prescan of the HTML standard ("prescan a byte stream to determine its encoding").
//!
//! The steps that guess UTF-16 from the first bytes are left out: UTF-16 is read only with a byte
//! order mark or a label from the caller.

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252, X_USER_DEFINED};

/// How many bytes the standard lets the prescan read.
const PRESCAN_LIMIT: usize = 1024;

/// Returns the encoding declared by a `meta` element in the first 1024 bytes of `input`.
pub(super) fn meta_encoding(input: &[u8]) -> Option<&'static Encoding> {
    let bytes = &input[..input.len().min(PRESCAN_LIMIT)];
    prescan(Cursor { bytes, position: 0 }).ok().flatten()
}

fn prescan(mut cursor: Cursor<'_>) -> Result<Option<&'static Encoding>, OutOfBytes> {
    while cursor.position < cursor.bytes.len() {
        let rest = &cursor.bytes[cursor.position..];
        if rest.starts_with(b"<!--") {
            // The dashes of `<!--` may also end the comment.
            cursor.position += 2;
            cursor.skip_past(b"-->")?;
        } else if opens_meta(rest) {
            cursor.position += b"<meta".len();
            if let Some(encoding) = cursor.meta()? {
                return Ok(Some(encoding));
            }
        } else if opens_tag(rest) {
            cursor.skip_while(|byte| !is_space(byte) && byte != b'>')?;
            while cursor.attribute()?.is_some() {}
        } else if rest.starts_with(b"<!") || rest.starts_with(b"</") || rest.starts_with(b"<?") {
            cursor.skip_past(b">")?;
        } else {
            cursor.position += 1;
        }
    }
    Ok(None)
}

fn opens_meta(rest: &[u8]) -> bool {
    rest.get(..5).is_some_and(|start| start.eq_ignore_ascii_case(b"<meta"))
        && rest.get(5).is_some_and(|&byte| is_space(byte) || byte == b'/')
}

fn opens_tag(rest: &[u8]) -> bool {
    matches!(rest, [b'<', b'/', letter, ..] | [b'<', letter, ..] if letter.is_ascii_alphabetic())
}

const fn is_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

struct Attribute {
    name: Vec<u8>,
    value: Vec<u8>,
}

/// The bytes ran out inside a construct, which ends the prescan.
struct OutOfBytes;

/// Position in the bytes being prescanned.
struct Cursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Result<u8, OutOfBytes> {
        self.bytes.get(self.position).copied().ok_or(OutOfBytes)
    }

    fn skip_while(&mut self, skip: impl Fn(u8) -> bool) -> Result<(), OutOfBytes> {
        while skip(self.peek()?) {
            self.position += 1;
        }
        Ok(())
    }

    /// Moves just past the next occurrence of `needle`.
    fn skip_past(&mut self, needle: &[u8]) -> Result<(), OutOfBytes> {
        let mut windows = self.bytes[self.position..].windows(needle.len());
        let found = windows.position(|window| window == needle).ok_or(OutOfBytes)?;
        self.position += found + needle.len();
        Ok(())
    }

    /// Reads the attributes of a `meta` element and returns the encoding they declare.
    fn meta(&mut self) -> Result<Option<&'static Encoding>, OutOfBytes> {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        let mut got_pragma = false;
        // `Some(true)` once `content` declared an encoding, which `http-equiv` has to confirm.
        let mut need_pragma = None;
        let mut charset = None;

        while let Some(Attribute { name, value }) = self.attribute()? {
            if seen.contains(&name) {
                continue;
            }
            match name.as_slice() {
                b"http-equiv" => got_pragma |= value == b"content-type",
                b"content" if need_pragma.is_none() => {
                    if let Some(encoding) = encoding_in_content(&value) {
                        charset = Some(encoding);
                        need_pragma = Some(true);
                    }
                }
                b"charset" => {
                    charset = Encoding::for_label(&value);
                    need_pragma = Some(false);
                }
                _ => {}
            }
            seen.push(name);
        }

        let confirmed = need_pragma.is_some_and(|needed| got_pragma || !needed);
        Ok(charset.filter(|_| confirmed).map(|declared| {
            if declared == UTF_16BE || declared == UTF_16LE {
                UTF_8
            } else if declared == X_USER_DEFINED {
                WINDOWS_1252
            } else {
                declared
            }
        }))
    }

    /// The "get an attribute" algorithm; names and values are lowercased.
    fn attribute(&mut self) -> Result<Option<Attribute>, OutOfBytes> {
        self.skip_while(|byte| is_space(byte) || byte == b'/')?;
        if self.peek()? == b'>' {
            return Ok(None);
        }

        let mut name = Vec::new();
        loop {
            match self.peek()? {
                b'=' if !name.is_empty() => break,
                byte if is_space(byte) => {
                    self.skip_while(is_space)?;
                    if self.peek()? != b'=' {
                        return Ok(Some(Attribute { name, value: Vec::new() }));
                    }
                    break;
                }
                b'/' | b'>' => return Ok(Some(Attribute { name, value: Vec::new() })),
                byte => name.push(byte.to_ascii_lowercase()),
            }
            self.position += 1;
        }

        self.position += 1;
        self.skip_while(is_space)?;
        let mut value = Vec::new();
        match self.peek()? {
            quote @ (b'"' | b'\'') => loop {
                self.position += 1;
                let byte = self.peek()?;
                if byte == quote {
                    self.position += 1;
                    break;
                }
                value.push(byte.to_ascii_lowercase());
            },
            _ => loop {
                let byte = self.peek()?;
                if is_space(byte) || byte == b'>' {
                    break;
                }
                value.push(byte.to_ascii_lowercase());
                self.position += 1;
            },
        }
        Ok(Some(Attribute { name, value }))
    }
}

/// The encoding named by the lowercased `content` of a `meta` element, as in
/// `text/html; charset=koi8-r`.
fn encoding_in_content(content: &[u8]) -> Option<&'static Encoding> {
    const KEY: &[u8] = b"charset";
    let mut rest = content;
    loop {
        let found = rest.windows(KEY.len()).position(|window| window == KEY)?;
        rest = rest[found + KEY.len()..].trim_ascii_start();
        if let Some(value) = rest.strip_prefix(b"=") {
            rest = value.trim_ascii_start();
            break;
        }
    }

    let label = match rest.split_first()? {
        (&quote @ (b'"' | b'\''), quoted) => &quoted[..quoted.iter().position(|&b| b == quote)?],
        _ => rest.split(|&byte| is_space(byte) || byte == b';').next()?,
    };
    Encoding::for_label(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(input: &str) -> Option<&'static str> {
        meta_encoding(input.as_bytes()).map(Encoding::name)
    }

    #[test]
    fn test_charset_attribute_forms() {
        for input in [
            "<meta charset=koi8-r>",
            "<META CharSet = \"KOI8-R\">",
            "<meta/charset='koi8-r'/>",
            "<!doctype html><html lang=en><head><meta charset=koi8-r >",
            "<meta a=\">\" charset=koi8-r>",
        ] {
            assert_eq!(declared(input), Some("KOI8-R"), "{input}");
        }
    }

    #[test]
    fn test_http_equiv_needs_both_attributes() {
        let both = "<meta content='text/html; charset=koi8-r; x' http-equiv=Content-Type>";
        let quoted = "<meta http-equiv=content-type content='charset=\"koi8-r\"'>";

        assert_eq!(declared(both), Some("KOI8-R"));
        assert_eq!(declared(quoted), Some("KOI8-R"));
        assert_eq!(declared("<meta content='charset=koi8-r'>"), None);
        assert_eq!(declared("<meta http-equiv=refresh content='charset=koi8-r'>"), None);
        assert_eq!(declared("<meta http-equiv=content-type content='charset=\"koi8-r'>"), None);
    }

    #[test]
    fn test_charset_beats_content() {
        let input = "<meta http-equiv=content-type content=charset=koi8-r charset=gbk>";

        assert_eq!(declared(input), Some("GBK"));
    }

    #[test]
    fn test_the_first_attribute_of_a_name_wins() {
        assert_eq!(declared("<meta charset=koi8-r charset=gbk>"), Some("KOI8-R"));
    }

    #[test]
    fn test_comments_and_other_tags_are_skipped() {
        for input in [
            "<!-- <meta charset=gbk> --><meta charset=koi8-r>",
            "<!--><meta charset=koi8-r>",
            "<a title='<meta charset=gbk>'><meta charset=koi8-r>",
            "</div x='<meta charset=gbk>'><meta charset=koi8-r>",
            "<?xml <meta charset=gbk><meta charset=koi8-r>",
            "<metax charset=gbk><meta charset=koi8-r>",
            "<meta charset=nope><meta charset=koi8-r>",
        ] {
            assert_eq!(declared(input), Some("KOI8-R"), "{input}");
        }
    }

    #[test]
    fn test_labels_are_overridden_as_the_standard_says() {
        assert_eq!(declared("<meta charset=utf-16le>"), Some("UTF-8"));
        assert_eq!(declared("<meta charset=utf-16be>"), Some("UTF-8"));
        assert_eq!(declared("<meta charset=x-user-defined>"), Some("windows-1252"));
    }

    #[test]
    fn test_prescan_stops_after_1024_bytes() {
        let meta = "<meta charset=koi8-r>";
        let at = |padding: usize| declared(&format!("{}{meta}", " ".repeat(padding)));

        assert_eq!(at(1024 - meta.len()), Some("KOI8-R"));
        assert_eq!(at(1024 - meta.len() + 1), None);
    }

    #[test]
    fn test_truncated_input_declares_nothing() {
        let full = "<!-- c --><a b='d'><meta http-equiv=content-type content=\"charset=gbk\">";
        for end in 0..full.len() {
            assert_eq!(declared(&full[..end]), None, "{:?}", &full[..end]);
        }
        assert_eq!(declared(full), Some("GBK"));
    }
}
