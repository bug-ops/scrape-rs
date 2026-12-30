//! One record per match of `--each`, with the fields read inside it (#481).

mod common;

use common::{assert_prints, assert_refused, dir, run_page, run_stdin};

const SHOP: &str = "<ul><li data-id=1><a href=/w>Widget</a> <span \
                    class=price>$19.99</span></li><li data-id=2><a href=/g>Gadget</a></li><li><a \
                    href=/d>Doohickey</a> <span class=price>$5.00</span></li></ul>";

#[test]
fn test_each_keeps_a_missing_field_in_its_csv_record() {
    assert_prints(
        SHOP,
        &["--each", "li", "-o", "csv", "-s", "name=a", "-s", "price=.price"],
        "name,price\nWidget,$19.99\nGadget,\nDoohickey,$5.00\n",
    );
}

#[test]
fn test_each_prints_one_json_object_per_line_in_field_order() {
    assert_prints(
        SHOP,
        &[
            "--each",
            "li",
            "-o",
            "json",
            "-s",
            "url=a@href",
            "-s",
            "price=.price",
            "-s",
            "id=@data-id",
        ],
        "{\"url\":\"/w\",\"price\":\"$19.99\",\"id\":\"1\"}\n{\"url\":\"/g\",\"price\":null,\"id\"\
         :\"2\"}\n{\"url\":\"/d\",\"price\":\"$5.00\",\"id\":null}\n",
    );
}

#[test]
fn test_each_reads_table_rows() {
    assert_prints(
        "<table><tr><td>a</td><td>1</td></tr><tr><td>b</td></tr></table>",
        &["--each", "tr", "-o", "csv", "-s", "n=td:nth-child(1)", "-s", "q=td:nth-child(2)"],
        "n,q\na,1\nb,\n",
    );
}

#[test]
fn test_each_without_a_record_exits_1_with_a_csv_header_only() {
    let json = run_page(SHOP, &["--each", "dl", "-o", "json", "-s", "n=a"]);
    assert_eq!((json.code, json.out.as_str()), (1, ""), "{}", json.err);

    let csv = run_page(SHOP, &["--each", "dl", "-o", "csv", "-s", "n=a"]);
    assert_eq!((csv.code, csv.out.as_str()), (1, "n\n"), "{}", csv.err);
}

#[test]
fn test_each_names_the_file_of_a_record() {
    let dir = dir(&[("a.html", "<p><b>1</b></p>"), ("b.html", "<p></p>")]);

    let run = run_stdin(&dir, &["--each", "p", "-o", "json", "-s", "n=b", "a.html", "b.html"], "");

    let expected = concat!(
        r#"{"file":"a.html","record":{"n":"1"}}"#,
        "\n",
        r#"{"file":"b.html","record":{"n":null}}"#,
        "\n",
    );
    assert_eq!((run.code, run.out.as_str()), (0, expected), "{}", run.err);
}

#[test]
fn test_each_refuses_what_cannot_make_a_record() {
    assert_refused(&["--each", "a", "-o", "json"], 4, "");
    assert_refused(&["--each", "a", "-s", "n=b"], 2, "--each");
    assert_refused(&["--each", "a", "-o", "json", "-s", "n=b", "-a", "href"], 2, "--each");
}
