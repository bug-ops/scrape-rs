"""Acceptance tests for #271 (configured parse errors) and #275 (binding parity)."""

import pytest

from scrape_rs import Soup, SoupConfig, parse_batch

STRAY_END_TAG = "<!DOCTYPE html><html><body></span></body></html>"
TOO_DEEP = "<div>" * 600


def test_soup_strict_mode_malformed_raises_value_error():
    with pytest.raises(ValueError):
        Soup(STRAY_END_TAG, SoupConfig(strict_mode=True))

    Soup(STRAY_END_TAG)


def test_soup_max_depth_exceeded_raises_value_error():
    with pytest.raises(ValueError):
        Soup("<div><div><div>x</div></div></div>", SoupConfig(max_depth=2))


def test_parse_fragment_max_depth_exceeded_raises_value_error():
    with pytest.raises(ValueError):
        Soup.parse_fragment("<div>" * 10, config=SoupConfig(max_depth=3))


@pytest.mark.parametrize("html", ["", "  \n "])
def test_soup_blank_input_is_accepted(html):
    assert Soup(html, SoupConfig(strict_mode=True)).find("p") is None


def test_parse_batch_error_names_first_failing_index():
    documents = ["<p>x</p>"] * 7 + [TOO_DEEP, TOO_DEEP]

    with pytest.raises(ValueError, match=r"\b7\b"):
        parse_batch(documents)


def test_children_by_name_ignores_ascii_case():
    tag = Soup("<section><div>a</div><p>b</p></section>").find("section")

    assert [child.text for child in tag.children_by_name("DIV")] == ["a"]


def test_text_nodes_returns_descendants_in_document_order():
    tag = Soup("<div>a<b>b<i>c</i></b>d</div>").find("div")

    assert tag.text_nodes() == ["a", "b", "c", "d"]
