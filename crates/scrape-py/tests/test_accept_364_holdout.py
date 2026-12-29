"""Holdout acceptance tests for #364 in Python."""

from scrape_rs import Soup


def test_bom_is_excluded_and_malformed_input_is_reported():
    soup = Soup.from_bytes(b"\xef\xbb\xbf<p>a\xff</p>", "windows-1251")
    assert soup.find("p").text == "a\ufffd"
    encoding = soup.encoding
    assert (encoding.name, encoding.source, encoding.had_replacements) == ("UTF-8", "bom", True)
