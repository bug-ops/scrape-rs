"""Holdout acceptance tests (Python)."""

import pytest

from scrape_rs import Soup, parse_batch


def test_of_type_pseudo_classes_in_select_text():
    soup = Soup("<div><h2>h</h2><p>1</p><p>2</p></div>")
    assert soup.select_text("p:first-of-type") == ["1"]
    assert soup.select_text("p:last-of-type") == ["2"]


def test_title_ignores_svg():
    assert Soup("<body><svg><title>icon</title></svg></body>").title is None


def test_get_default_keyword_on_a_present_attribute():
    a = Soup("<a href=''>l</a>").find("a")
    assert a.get("href", "d") == ""


def test_found_leaf_passes_an_if():
    assert Soup("<p></p>").find("p")


def test_parse_batch_keyword_n_threads_without_config():
    assert [s.title for s in parse_batch(["<title>a</title>"], n_threads=1)] == ["a"]
    with pytest.raises(TypeError):
        parse_batch(["x"], None, {"max_depth": 1})
