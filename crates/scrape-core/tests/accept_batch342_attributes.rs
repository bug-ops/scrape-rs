//! Acceptance tests for the `Attributes` contract of #351.

use scrape_core::Soup;

fn pairs<'a, N: AsRef<str> + 'a, V: AsRef<str> + 'a>(
    iter: impl IntoIterator<Item = (N, V)>,
) -> Vec<(String, String)> {
    iter.into_iter().map(|(n, v)| (n.as_ref().to_owned(), v.as_ref().to_owned())).collect()
}

#[test]
fn test_attrs_iterate_in_source_order() {
    let soup = Soup::parse("<a z=1 b=2 m=3 a=4 2=x 1=y>l</a>");
    let attrs = soup.find("a").expect("valid").expect("a").attrs().expect("element");
    let expected: Vec<(String, String)> =
        [("z", "1"), ("b", "2"), ("m", "3"), ("a", "4"), ("2", "x"), ("1", "y")]
            .map(|(n, v)| (n.into(), v.into()))
            .into();

    assert_eq!(pairs(attrs.iter()), expected);
    assert_eq!(pairs(attrs), expected);
    assert_eq!(attrs.len(), 6);
}

#[test]
fn test_attrs_names_are_unique_and_the_first_occurrence_wins() {
    let soup = Soup::parse("<a x=1 y=2 x=3 X=4></a>");
    let attrs = soup.find("a").expect("valid").expect("a").attrs().expect("element");

    assert_eq!(attrs.len(), 2);
    assert_eq!(attrs.get("x"), Some("1"));
    assert!(attrs.contains_key("y"));
    assert!(!attrs.contains_key("X"));
    assert!(!attrs.is_empty());
}
