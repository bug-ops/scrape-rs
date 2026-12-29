//! Bounding and trimming the output: `--limit`, `--json-keys` (#482) and `--exclude` (#485).

mod common;

use common::{assert_prints, assert_refused};

#[test]
fn test_limit_bounds_the_matches_of_each_selector() {
    let html = "<p>1</p><p>2</p><p>3</p><b>4</b><b>5</b><b>6</b>";

    assert_prints(html, &["--limit", "2", "p"], "1\n2\n");
    assert_prints(html, &["--limit", "1", "-s", "p=p", "-s", "b=b"], "p: 1\nb: 4\n");
    assert_refused(&["--limit", "0", "a"], 2, "--limit");
    assert_refused(&["--limit", "2", "-1", "a"], 2, "--limit");
}

#[test]
fn test_json_keys_prints_only_the_chosen_keys_in_a_fixed_order() {
    let html = "<p id=a>x</p>";

    assert_prints(html, &["-o", "json", "--json-keys", "text", "p"], "[{\"text\":\"x\"}]\n");
    assert_prints(
        html,
        &["-o", "json", "--json-keys", "text,attrs", "p"],
        "[{\"attrs\":{\"id\":\"a\"},\"text\":\"x\"}]\n",
    );
    assert_refused(&["--json-keys", "text", "a"], 2, "--json-keys");
    assert_refused(&["-o", "json", "--json-keys", "name", "a"], 2, "name");
}

#[test]
fn test_exclude_leaves_matching_descendants_out_of_text() {
    let html = "<article>Price: <b>5</b><script>var x = 1;</script><style>p{}</style></article>";

    assert_prints(html, &["--exclude", "script, style", "article"], "Price: 5\n");
    // The matched element itself is never excluded.
    assert_prints(html, &["--exclude", "article, b", "-1", "b"], "5\n");
    assert_refused(&["--exclude", "a[", "a"], 2, "a[");
    assert_refused(&["--exclude", "b", "-a", "href", "a"], 2, "--exclude");
}
