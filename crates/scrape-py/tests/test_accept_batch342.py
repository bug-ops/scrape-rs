"""Acceptance tests for #342, #351, #360, #368, #387, #390, #414 and #415 in Python."""

import itertools
import threading
import time

import pytest

from scrape_rs import CompiledSelector, Soup, SoupConfig, parse_batch

LIST = "<ul><li>1</li><li>2</li><li>3</li></ul>"


def test_nth_child_returns_the_counted_items():
    soup = Soup(LIST)
    assert [li.text for li in soup.find_all("li:nth-child(odd)")] == ["1", "3"]
    assert [li.text for li in soup.find_all("li:nth-child(2)")] == ["2"]


def test_attrs_follow_source_order():
    soup = Soup('<a z="1" b="2" m="3" 2="x" 1="y">l</a>')
    assert list(soup.find("a").attrs) == ["z", "b", "m", "2", "1"]


def test_scope_selects_direct_children():
    div = Soup("<div><p>a</p><section><p>b</p></section></div>").find("div")
    assert [p.text for p in div.find_all(":scope > p")] == ["a"]
    assert div.select_text(":scope > p") == ["a"]


@pytest.mark.parametrize("default", ["", "fallback", None, 0, []])
def test_get_returns_the_default_unchanged(default):
    a = Soup("<a href='/x'>l</a>").find("a")
    assert a.get("missing", default) is default
    assert a.get("missing", default=default) is default
    assert a.get("href", default) == "/x"


def test_tag_without_child_elements_is_true():
    title = Soup("<title>T</title><br>")
    assert bool(title.find("title")) is True
    assert bool(title.find("br")) is True
    assert len(title.find("title")) == 0


def test_matches_and_matches_compiled():
    li = Soup(LIST).find_all("li")[1]
    for selector, expected in [("li", True), ("ul > li:nth-child(2)", True), ("p", False)]:
        assert li.matches(selector) is expected
        assert li.matches_compiled(CompiledSelector.compile(selector)) is expected
    with pytest.raises(ValueError):
        li.matches("li[")


def test_selector_error_has_the_core_text():
    soup = Soup("<p>x</p>")
    for call in (soup.find, soup.find_all, CompiledSelector.compile, soup.find("p").closest):
        with pytest.raises(ValueError) as error:
            call("div[")
        assert str(error.value).startswith("invalid selector at line 1, column 5: ")


@pytest.mark.parametrize("n_threads", [None, 2])
def test_parse_batch_applies_the_config(n_threads):
    documents = ["<p><!--c-->a</p>", "<p>b</p>"]
    config = SoupConfig(include_comments=True)

    soups = parse_batch(documents, n_threads, config)
    assert [s.to_html() for s in soups] == [Soup(d, config=config).to_html() for d in documents]
    assert "<!--c-->" in soups[0].to_html()

    with pytest.raises(ValueError, match="document 1"):
        parse_batch(["x", "<div><div><div><div>"], config=SoupConfig(max_depth=3))


def test_parse_batch_config_can_be_omitted():
    assert len(parse_batch(["<p>a</p>"], config=None)) == 1


def test_parse_releases_the_gil():
    html = "<div class='a'><p>text &amp; more</p></div>" * 150_000
    ticks = []
    stop = threading.Event()

    def clock():
        while not stop.is_set():
            ticks.append(time.perf_counter())
            time.sleep(0.001)

    thread = threading.Thread(target=clock)
    thread.start()
    try:
        time.sleep(0.05)
        start = time.perf_counter()
        Soup(html)
        end = time.perf_counter()
    finally:
        stop.set()
        thread.join()

    inside = [start, *(t for t in ticks if start < t < end), end]
    stall = max(b - a for a, b in itertools.pairwise(inside))
    assert stall < (end - start) / 2, f"stalled {stall:.3f}s of {end - start:.3f}s"
