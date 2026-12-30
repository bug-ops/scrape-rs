//! Holdout: field scoping, the attribute suffix and record counting (#481).

mod common;

use common::{assert_prints, dir, run_stdin};

#[test]
fn test_each_field_matches_descendants_with_ancestors_outside_the_record() {
    assert_prints(
        "<div class=box><section><b>x</b><section><i>y</i></section></section></div>",
        &[
            "--each",
            "section",
            "-o",
            "csv",
            "-s",
            "b=.box b",
            "-s",
            "i=:scope > i",
            "-s",
            "s=section i",
        ],
        "b,i,s\nx,,y\n,y,y\n",
    );
}

#[test]
fn test_each_tells_an_attribute_suffix_from_an_at_sign_in_the_selector() {
    assert_prints(
        "<p><a href=\"mailto:a@b.org\">m</a></p>",
        &[
            "--each",
            "p",
            "-o",
            "json",
            "-s",
            "t=a[href=\"mailto:a@b.org\"]",
            "-s",
            "h=a[href$=\"@b.org\"]@href",
            "-s",
            "me=:scope",
        ],
        "{\"t\":\"m\",\"h\":\"mailto:a@b.org\",\"me\":\"m\"}\n",
    );
}

#[test]
fn test_each_counts_records_for_first_and_keeps_an_empty_record() {
    assert_prints(
        "<p></p><p><b>2</b></p>",
        &["--each", "p", "-1", "-o", "json", "-s", "n=b"],
        "{\"n\":null}\n",
    );
}

#[test]
fn test_each_strips_field_text_and_heads_several_files_with_file() {
    let dir = dir(&[("a.html", "<p><b> <i>1</i> <i>2</i> </b></p>"), ("b.html", "<hr>")]);

    let run = run_stdin(
        &dir,
        &[
            "--each",
            "p",
            "-o",
            "csv",
            "--strip",
            "--separator",
            "/",
            "-s",
            "n=b",
            "a.html",
            "b.html",
        ],
        "",
    );

    assert_eq!((run.code, run.out.as_str()), (0, "file,n\na.html,1/2\n"), "{}", run.err);
}
