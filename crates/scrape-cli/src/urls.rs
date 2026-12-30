//! Resolving the URLs of attributes against the base of their document (`--absolute-urls`).

use scrape_core::{Namespace, Node, NodeKind, Soup, Tag};
use url::Url;

use crate::input::Markup;

/// The attributes whose value is one URL.
const URL_ATTRIBUTES: [&str; 10] = [
    "action",
    "background",
    "cite",
    "data",
    "formaction",
    "href",
    "longdesc",
    "manifest",
    "poster",
    "src",
];

/// The longest base that is used. Every relative link of a page repeats it, so without a bound the
/// output grows with the square of the page.
pub const MAX_BASE_LEN: usize = 8 * 1024;

/// What `--absolute-urls` and `--base-url` say.
#[derive(Debug)]
pub struct AbsoluteUrls {
    /// The base of files and stdin, from `--base-url`.
    pub base_url: Option<Url>,
    /// Only HTML has a `base` element.
    pub markup: Markup,
}

/// The bases of one document, without user info.
#[derive(Debug, Default)]
pub struct Bases {
    /// What links are resolved against; `None` leaves them as written.
    pub links: Option<Url>,
    /// What the `href` of a `base` element is resolved against, since it declares the other.
    pub address: Option<Url>,
}

impl AbsoluteUrls {
    /// The bases of a document. Its address is the `address` it was fetched from or else
    /// `--base-url`; links are resolved against its first `<base href>`, and against the address
    /// without one. A base longer than [`MAX_BASE_LEN`] is not used.
    pub fn bases_of(&self, soup: &Soup, address: Option<&str>) -> Bases {
        let address =
            address.and_then(|address| Url::parse(address).ok()).or_else(|| self.base_url.clone());
        let element = match self.markup {
            Markup::Html => soup.select("base[href]").unwrap_or_default(),
            Markup::Xml => Vec::new(),
        };
        let declared = element
            .into_iter()
            .find(is_html_base)
            .and_then(|base| base.get("href"))
            .and_then(|href| Url::options().base_url(address.as_ref()).parse(href).ok())
            // A browser ignores a base such as `data:` that nothing can be resolved against.
            .filter(|url| !url.cannot_be_a_base() && is_short(url));
        let address = address.filter(is_short).map(without_user_info);

        Bases { links: declared.map(without_user_info).or_else(|| address.clone()), address }
    }
}

fn is_short(url: &Url) -> bool {
    url.as_str().len() <= MAX_BASE_LEN
}

/// Whether `tag` is the `base` element of HTML. One in `<svg>` or `<math>` declares nothing.
pub fn is_html_base(tag: &Tag<'_>) -> bool {
    matches!(
        tag.document().get(tag.node_id()).map(Node::kind),
        Some(NodeKind::Element { name, namespace: Namespace::Html, .. }) if name == "base"
    )
}

fn without_user_info(mut url: Url) -> Url {
    // Fails only for a URL that has no place for user info.
    if url.set_username("").and_then(|()| url.set_password(None)).is_err() {
        tracing::debug!("the base URL has no user info to remove");
    }
    url
}

/// The absolute URL of `value`, or `None` if the attribute `name` holds no URL or the value
/// cannot be resolved.
pub fn resolve(base: &Url, name: &str, value: &str) -> Option<String> {
    // `-a` finds an HTML attribute however its name is written.
    if !URL_ATTRIBUTES.iter().any(|url| url.eq_ignore_ascii_case(name)) {
        return None;
    }
    base.join(value).ok().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(html: &str, address: Option<&str>, base_url: Option<&str>) -> Option<String> {
        let urls = AbsoluteUrls {
            base_url: base_url.map(|url| Url::parse(url).unwrap()),
            markup: Markup::Html,
        };
        urls.bases_of(&Soup::parse(html), address).links.map(String::from)
    }

    #[test]
    fn test_the_first_base_element_is_resolved_against_the_address() {
        let html = "<base target=x><base href=/a/><base href=/b/>";

        assert_eq!(base(html, Some("http://h/c/d"), None).as_deref(), Some("http://h/a/"));
        assert_eq!(base(html, None, Some("http://o/")).as_deref(), Some("http://o/a/"));
        assert_eq!(base(html, None, None), None);
    }

    #[test]
    fn test_a_base_that_cannot_be_used_falls_back_to_the_address() {
        for html in ["<p>", "<base href='data:,x'>", "<base href='http://['>"] {
            assert_eq!(
                base(html, Some("http://h/c"), None).as_deref(),
                Some("http://h/c"),
                "{html}"
            );
        }
    }

    #[test]
    fn test_user_info_of_a_base_is_dropped() {
        for html in ["<p>", "<base href=https://u:secret@h/>", "<base href=x/>"] {
            let found = base(html, Some("http://u:secret@h/"), None).unwrap();

            assert!(!found.contains('@'), "{found}");
        }
    }

    #[test]
    fn test_a_base_of_foreign_content_is_not_the_base() {
        for html in ["<svg><base href=http://evil/></base></svg>", "<math><base href=http://evil/>"]
        {
            assert_eq!(base(html, None, Some("http://o/")).as_deref(), Some("http://o/"), "{html}");

            let both = format!("{html}</svg></math><base href=/a/>");

            assert_eq!(base(&both, None, Some("http://o/")).as_deref(), Some("http://o/a/"));
        }
    }

    #[test]
    fn test_an_overlong_base_is_not_used() {
        let path = "a".repeat(MAX_BASE_LEN);
        let declared = format!("<base href=http://h/{path}/>");
        let address = format!("http://h/{path}");

        assert_eq!(base(&declared, Some("http://o/"), None).as_deref(), Some("http://o/"));
        assert_eq!(base(&declared, None, None), None);
        assert_eq!(base("<p>", Some(&address), None), None);
        // A declared base counts by its own length, once resolved.
        assert_eq!(base("<base href=x>", Some(&address), None).as_deref(), Some("http://h/x"));
        assert_eq!(
            base("<base href=http://o/>", Some(&address), None).as_deref(),
            Some("http://o/")
        );
    }

    #[test]
    fn test_only_url_attributes_are_resolved() {
        let base = Url::parse("http://h/a/b").unwrap();

        assert_eq!(resolve(&base, "src", " c ").as_deref(), Some("http://h/a/c"));
        assert_eq!(resolve(&base, "HREF", "c").as_deref(), Some("http://h/a/c"));
        assert_eq!(resolve(&base, "href", "mailto:x@y").as_deref(), Some("mailto:x@y"));
        assert_eq!(resolve(&base, "href", "http://["), None);
        assert_eq!(resolve(&base, "srcset", "c"), None);
        assert_eq!(resolve(&base, "class", "c"), None);
    }
}
