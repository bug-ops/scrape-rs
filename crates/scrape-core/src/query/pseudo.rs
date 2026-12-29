//! Pseudo-classes that are not about the position in the tree: links, form states, `:lang()` and
//! the `:-scrape-contains()` extension.
//!
//! Everything is decided from the static markup, by the definitions of the HTML standard. The
//! form states and `:lang()` match HTML elements only; links match in HTML, SVG and `MathML`.

use std::fmt;

use cssparser::ToCss;

use crate::{
    dom::{Attributes, Document, Namespace, NodeId, NodeKind},
    serialize::collect_text,
};

/// Pseudo-class variants (non-tree-structural).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NonTSPseudoClass {
    /// `:link`.
    Link,
    /// `:any-link`.
    AnyLink,
    /// `:checked`.
    Checked,
    /// `:selected`, an extension.
    Selected,
    /// `:disabled`.
    Disabled,
    /// `:enabled`.
    Enabled,
    /// `:required`.
    Required,
    /// `:optional`.
    Optional,
    /// `:read-only`.
    ReadOnly,
    /// `:lang()` with its language ranges.
    Lang(Box<[String]>),
    /// `:-scrape-contains()` with the text to look for, an extension.
    Contains(Box<str>),
}

impl NonTSPseudoClass {
    /// The pseudo-class called `name`, which is lowercase and takes no argument.
    pub(super) fn plain(name: &str) -> Option<Self> {
        Some(match name {
            "link" => Self::Link,
            "any-link" => Self::AnyLink,
            "checked" => Self::Checked,
            "selected" => Self::Selected,
            "disabled" => Self::Disabled,
            "enabled" => Self::Enabled,
            "required" => Self::Required,
            "optional" => Self::Optional,
            "read-only" => Self::ReadOnly,
            _ => return None,
        })
    }

    /// Whether the answer for an element can change with other nodes of the document.
    pub(super) const fn depends_on_tree(&self) -> bool {
        match self {
            Self::Disabled | Self::Enabled | Self::ReadOnly | Self::Lang(_) | Self::Contains(_) => {
                true
            }
            Self::Link
            | Self::AnyLink
            | Self::Checked
            | Self::Selected
            | Self::Required
            | Self::Optional => false,
        }
    }

    /// Whether the node `id` of `doc` is in this state.
    // Inlined into the matcher, this slows down selectors that have no pseudo-class at all.
    #[inline(never)]
    pub(super) fn matches(&self, doc: &Document, id: NodeId) -> bool {
        match self {
            Self::Link | Self::AnyLink => return is_link(doc, id),
            Self::Contains(needle) => {
                let mut text = String::new();
                collect_text(doc, id, &mut text);
                return text.contains(&**needle);
            }
            _ => {}
        }

        let Some(element) = HtmlElement::of(doc, id) else { return false };
        match self {
            Self::Checked => element.is_checked(),
            Self::Selected => element.is_selected(),
            Self::Disabled => element.can_be_disabled() && element.is_disabled(),
            Self::Enabled => element.can_be_disabled() && !element.is_disabled(),
            Self::Required => element.takes_required() && element.has("required"),
            Self::Optional => element.is_form_field() && !element.is_required(),
            Self::ReadOnly => !element.is_read_write(),
            Self::Lang(ranges) => element
                .language()
                .is_some_and(|tag| ranges.iter().any(|range| language_matches(range, tag))),
            Self::Link | Self::AnyLink | Self::Contains(_) => false,
        }
    }
}

impl selectors::parser::NonTSPseudoClass for NonTSPseudoClass {
    fn is_active_or_hover(&self) -> bool {
        false
    }

    fn is_user_action_state(&self) -> bool {
        false
    }
}

impl ToCss for NonTSPseudoClass {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        match self {
            Self::Link => dest.write_str(":link"),
            Self::AnyLink => dest.write_str(":any-link"),
            Self::Checked => dest.write_str(":checked"),
            Self::Selected => dest.write_str(":selected"),
            Self::Disabled => dest.write_str(":disabled"),
            Self::Enabled => dest.write_str(":enabled"),
            Self::Required => dest.write_str(":required"),
            Self::Optional => dest.write_str(":optional"),
            Self::ReadOnly => dest.write_str(":read-only"),
            Self::Lang(ranges) => {
                let mut separator = ":lang(";
                for range in ranges {
                    dest.write_str(separator)?;
                    cssparser::serialize_string(range, dest)?;
                    separator = ", ";
                }
                dest.write_str(")")
            }
            Self::Contains(needle) => {
                dest.write_str(":-scrape-contains(")?;
                cssparser::serialize_string(needle, dest)?;
                dest.write_str(")")
            }
        }
    }
}

/// Whether the node is a link: `<a href>` inside `<svg>` is one too, but XML has no links.
pub(super) fn is_link(doc: &Document, id: NodeId) -> bool {
    matches!(
        doc.get(id).map(|node| &node.kind),
        Some(NodeKind::Element { name, namespace, attributes, .. })
            if *namespace != Namespace::Xml
                && matches!(name.as_str(), "a" | "area" | "link") && attributes.contains_key("href")
    )
}

/// An element of the HTML namespace, the only kind that has a form state or `:lang()`.
#[derive(Clone, Copy)]
struct HtmlElement<'a> {
    doc: &'a Document,
    id: NodeId,
    name: &'a str,
    attributes: &'a Attributes,
}

impl<'a> HtmlElement<'a> {
    fn of(doc: &'a Document, id: NodeId) -> Option<Self> {
        match &doc.get(id)?.kind {
            NodeKind::Element { name, namespace: Namespace::Html, attributes, .. } => {
                Some(Self { doc, id, name, attributes })
            }
            _ => None,
        }
    }

    fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    fn is_any(&self, names: &[&str]) -> bool {
        names.iter().any(|name| self.is(name))
    }

    fn has(&self, attribute: &str) -> bool {
        self.attributes.get(attribute).is_some()
    }

    /// The `type` of an `input`; an unknown one behaves as `text`, which no list here leaves out.
    fn input_type_is_any(&self, types: &[&str]) -> bool {
        let value = self.attributes.get("type").unwrap_or("text");
        types.iter().any(|kind| value.eq_ignore_ascii_case(kind))
    }

    fn is_checked(&self) -> bool {
        self.is("input") && self.has("checked") && self.input_type_is_any(&["checkbox", "radio"])
            || self.is_selected()
    }

    fn is_selected(&self) -> bool {
        self.is("option") && self.has("selected")
    }

    fn can_be_disabled(&self) -> bool {
        self.is_any(&["button", "input", "select", "textarea", "optgroup", "option", "fieldset"])
    }

    fn is_disabled(&self) -> bool {
        if self.has("disabled") {
            return true;
        }
        if self.is("option") {
            return self.parent().is_some_and(|p| p.is("optgroup") && p.has("disabled"));
        }
        !self.is("optgroup") && self.is_in_disabled_fieldset()
    }

    /// A disabled `fieldset` disables what it holds, except inside its first `legend` child.
    fn is_in_disabled_fieldset(&self) -> bool {
        let doc = self.doc;
        let mut inner = self.id;
        while let Some(outer) = doc.parent(inner) {
            if Self::of(doc, outer).is_some_and(|o| o.is("fieldset") && o.has("disabled"))
                && !doc.index().is_first_legend(inner)
            {
                return true;
            }
            inner = outer;
        }
        false
    }

    fn parent(&self) -> Option<Self> {
        Self::of(self.doc, self.doc.parent(self.id)?)
    }

    /// The element and its HTML ancestors, those beyond a foreign element included.
    fn inclusive_ancestors(&self) -> impl Iterator<Item = Self> {
        let doc = self.doc;
        std::iter::successors(Some(self.id), |&id| doc.parent(id))
            .filter_map(move |id| Self::of(doc, id))
    }

    fn takes_required(&self) -> bool {
        self.is_any(&["select", "textarea"])
            || self.is("input")
                && !self.input_type_is_any(&[
                    "hidden", "range", "color", "submit", "image", "reset", "button",
                ])
    }

    fn is_form_field(&self) -> bool {
        self.is_any(&["input", "select", "textarea"])
    }

    fn is_required(&self) -> bool {
        self.takes_required() && self.has("required")
    }

    /// Whether the user could type here: a writable text control, or editable content.
    fn is_read_write(&self) -> bool {
        let writable = || !self.has("readonly") && !self.is_disabled();
        if self.is("textarea") {
            return writable();
        }
        if self.is("input") {
            let takes_readonly = !self.input_type_is_any(&[
                "hidden", "range", "color", "checkbox", "radio", "file", "submit", "image",
                "reset", "button",
            ]);
            return takes_readonly && writable();
        }
        self.is_editable()
    }

    /// The nearest `contenteditable` with a valid value decides.
    fn is_editable(&self) -> bool {
        self.inclusive_ancestors()
            .find_map(|element| {
                let value = element.attributes.get("contenteditable")?;
                if ["", "true", "plaintext-only"].iter().any(|v| value.eq_ignore_ascii_case(v)) {
                    Some(true)
                } else {
                    value.eq_ignore_ascii_case("false").then_some(false)
                }
            })
            .unwrap_or(false)
    }

    /// The language of the nearest `lang` or `xml:lang`, foreign ancestors included. An empty
    /// value means that the language is unknown.
    fn language(&self) -> Option<&'a str> {
        let doc = self.doc;
        std::iter::successors(Some(self.id), |&id| doc.parent(id))
            .find_map(|id| {
                let NodeKind::Element { namespace, attributes, .. } = &doc.get(id)?.kind else {
                    return None;
                };
                // As in browsers: `xml:lang` wins on SVG and `MathML`, and counts on HTML
                // elements only when there is no `lang`.
                let [preferred, other] = match namespace {
                    Namespace::Html => ["lang", "xml:lang"],
                    Namespace::Svg | Namespace::MathMl | Namespace::Xml => ["xml:lang", "lang"],
                };
                attributes.get(preferred).or_else(|| attributes.get(other))
            })
            .filter(|tag| !tag.is_empty())
    }
}

/// Extended filtering of RFC 4647, section 3.3.2.
fn language_matches(range: &str, tag: &str) -> bool {
    let mut range = range.split('-');
    let mut tag = tag.split('-');
    let (Some(first_wanted), Some(first)) = (range.next(), tag.next()) else { return false };
    if first_wanted != "*" && !first_wanted.eq_ignore_ascii_case(first) {
        return false;
    }

    range.filter(|wanted| *wanted != "*").all(|wanted| {
        // A singleton starts an extension, which the range must name to get into.
        tag.by_ref()
            .find(|subtag| subtag.eq_ignore_ascii_case(wanted) || subtag.len() == 1)
            .is_some_and(|subtag| subtag.eq_ignore_ascii_case(wanted))
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::language_matches;
    use crate::Soup;

    fn ids(html: &str, selector: &str) -> Vec<String> {
        Soup::parse(html)
            .find_all(selector)
            .unwrap()
            .iter()
            .map(|tag| tag.get("id").unwrap_or("?").to_owned())
            .collect()
    }

    #[test]
    fn test_extended_language_filtering() {
        for (range, tag) in [
            ("de", "de-DE"),
            ("de-DE", "de-Latn-DE"),
            ("de-*-DE", "de-DE-x-goethe"),
            ("*-CH", "fr-ch"),
            ("*", "en"),
            ("de-x-goethe", "de-x-goethe"),
        ] {
            assert!(language_matches(range, tag), "{range} {tag}");
        }
        for (range, tag) in
            [("de-DE", "de"), ("de-DE", "de-x-DE"), ("en", "eng"), ("de-DE", "de-Deva")]
        {
            assert!(!language_matches(range, tag), "{range} {tag}");
        }
    }

    #[test]
    fn test_required_and_optional_split_the_form_fields() {
        let html = "<input id=a required><input id=b type=hidden required><input id=c type=odd \
                    required><select id=d></select><div id=e required></div>";

        assert_eq!(ids(html, ":required"), ["a", "c"]);
        assert_eq!(ids(html, ":optional"), ["b", "d"]);
    }

    #[test]
    fn test_read_only_leaves_out_controls_and_editable_content() {
        let html = "<body id=body><input id=a><input id=b readonly><input id=c \
                    type=checkbox><textarea id=d></textarea><textarea id=e \
                    disabled></textarea><div id=f contenteditable><p id=g \
                    contenteditable=bogus></p><p id=h contenteditable=false></p><input id=i \
                    readonly></div></body>";

        assert_eq!(ids(html, "body :read-only"), ["b", "c", "e", "h", "i"]);
    }

    #[test]
    fn test_states_are_for_html_elements_but_links_are_not() {
        let html = "<svg lang=en><a id=a href=x></a><input id=b \
                    disabled></input><foreignObject><p id=c></p></foreignObject></svg>";

        assert_eq!(ids(html, ":disabled"), [""; 0]);
        assert_eq!(ids(html, ":lang(en)"), ["c"]);
        assert_eq!(ids(html, ":link"), ["a"]);
        assert_eq!(ids(html, ":any-link"), ["a"]);
    }

    #[test]
    fn test_states_are_inherited_through_foreign_elements() {
        let disabled = "<fieldset disabled><svg><foreignObject><input \
                        id=a></foreignObject></svg><input id=b></fieldset>";
        let legend = "<fieldset disabled><legend><svg><foreignObject><input \
                      id=c></foreignObject></svg></legend></fieldset>";
        let editable =
            "<div contenteditable><svg><foreignObject><p id=d></p></foreignObject></svg></div>";

        assert_eq!(ids(disabled, "input:disabled"), ["a", "b"]);
        assert_eq!(ids(disabled, "input:enabled"), [""; 0]);
        assert_eq!(ids(legend, "input:enabled"), ["c"]);
        assert_eq!(ids(editable, "p:read-only"), [""; 0]);
    }

    #[test]
    fn test_controls_in_a_late_first_legend_are_matched_in_linear_time() {
        const COUNT: usize = 40_000;
        let html = format!(
            "<fieldset disabled>{}<legend>{}",
            "<br>".repeat(COUNT),
            "<input>".repeat(COUNT)
        );
        let soup = Soup::parse(&html);

        for (selector, matches) in
            [("input:enabled", COUNT), ("input:disabled", 0), ("input:read-only", 0)]
        {
            let started = Instant::now();
            assert_eq!(soup.find_all(selector).unwrap().len(), matches, "{selector}");
            // Linear matching takes milliseconds, quadratic matching minutes.
            assert!(started.elapsed() < Duration::from_secs(10), "{selector}");
        }
    }

    #[test]
    fn test_xml_lang_wins_over_lang_on_foreign_elements() {
        for [root, integration_point] in [["svg", "foreignObject"], ["math", "mi"]] {
            let html = format!(
                "<{root} lang=en xml:lang=fr><{integration_point}><p \
                 id=a></p></{integration_point}></{root}>"
            );

            assert_eq!(ids(&html, "p:lang(fr)"), ["a"], "{root}");
            assert_eq!(ids(&html, "p:lang(en)"), [""; 0], "{root}");
        }
    }

    #[test]
    fn test_lang_wins_over_xml_lang_on_html_elements() {
        let html = "<p id=a lang=en xml:lang=fr></p><p id=b xml:lang=fr></p>";

        assert_eq!(ids(html, "p:lang(en)"), ["a"]);
        assert_eq!(ids(html, "p:lang(fr)"), ["b"]);
    }

    #[test]
    fn test_names_are_case_insensitive_and_serialize_back() {
        assert_eq!(ids("<input id=a checked type=Radio>", ":CHECKED"), ["a"]);
        assert_eq!(ids("<p id=a lang=fr></p>", ":LANG(\"FR\")"), ["a"]);
        assert_eq!(ids("<p id=a>x</p>", ":-Scrape-Contains('x')"), ["?", "?", "a"]);
    }
}
