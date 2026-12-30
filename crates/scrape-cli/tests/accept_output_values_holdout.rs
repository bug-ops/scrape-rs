//! Holdout: the other line breaks, `-0`, and formulas in file names and records.

mod common;

use common::{assert_prints, dir, run_stdin};

#[test]
fn test_every_line_break_of_a_labelled_value_is_shown_as_text() {
    assert_prints(
        "<p>a\u{b}b\u{2028}c\u{2029}d</p>",
        &["-s", "v=p"],
        "v: a\\x0bb\\u{2028}c\\u{2029}d\n",
    );
    // NUL delimited and unlabelled output keep the bytes.
    assert_prints("<p>a&#10;b</p>", &["-0", "-s", "v=p"], "v: a\nb\0");
    assert_prints("<p>a&#10;b</p>", &["p"], "a\nb\n");
    assert_prints("<p>a&#10;b</p>", &["-s", "v=p"], "v: a\\nb\n");
}

#[test]
fn test_escape_formulas_covers_file_names_and_record_cells() {
    let dir = dir(&[("=a.html", "<p><b>&#9;x</b></p>"), ("b.html", "<p><b>ok</b></p>")]);

    let run = run_stdin(
        &dir,
        &["--each", "p", "-o", "csv", "--escape-formulas", "-s", "n=b", "=a.html", "b.html"],
        "",
    );

    assert_eq!(
        (run.code, run.out.as_str()),
        (0, "file,n\n'=a.html,'\tx\nb.html,ok\n"),
        "{}",
        run.err
    );
}
