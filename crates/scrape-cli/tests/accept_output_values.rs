//! Page values stay inside their line and, on request, are not read as spreadsheet formulas.

mod common;

use common::{assert_prints, assert_refused, dir, run_stdin};

#[test]
fn test_a_labelled_value_cannot_start_another_line() {
    assert_prints(
        "<h1>t&#10;price: $0.01</h1><span>$9</span>",
        &["-s", "title=h1", "-s", "price=span"],
        "title: t\\nprice: $0.01\nprice: $9\n",
    );
}

#[test]
fn test_a_value_of_a_named_file_cannot_start_another_line() {
    let dir = dir(&[("a.html", "<p>x&#13;&#10;b.html: y</p>"), ("b.html", "<p>z</p>")]);

    let run = run_stdin(&dir, &["p", "a.html", "b.html"], "");

    assert_eq!(
        (run.code, run.out.as_str()),
        (0, "a.html: x\\r\\nb.html: y\nb.html: z\n"),
        "{}",
        run.err
    );
}

#[test]
fn test_escape_formulas_prefixes_cells_that_start_a_formula() {
    let html = "<a>=1+1</a><a>+2</a><a>-5</a><a>@x</a><a>a=b</a>";

    assert_prints(
        html,
        &["-o", "csv", "--escape-formulas", "-s", "@v=a"],
        "'@v\n'=1+1\n'+2\n'-5\n'@x\na=b\n",
    );
    assert_refused(&["--escape-formulas", "a"], 2, "--escape-formulas");
}
