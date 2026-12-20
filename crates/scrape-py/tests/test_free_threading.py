"""Behaviour under concurrent access, which only free-threaded CPython exercises fully."""

import sys
import sysconfig
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier

import pytest

from scrape_rs import Soup

THREADS = 8


def test_shared_tag_iterator_yields_each_child_once() -> None:
    soup = Soup("<ul>" + "".join(f"<li>{i}</li>" for i in range(20_000)) + "</ul>")
    ul = soup.find("ul")
    assert ul is not None
    iterator = iter(ul)
    barrier = Barrier(THREADS)

    def drain() -> list[str]:
        barrier.wait()
        return [tag.text for tag in iterator]

    with ThreadPoolExecutor(THREADS) as pool:
        results = [pool.submit(drain) for _ in range(THREADS)]
        texts = [text for result in results for text in result.result()]

    assert sorted(texts, key=int) == [str(i) for i in range(20_000)]


@pytest.mark.skipif(
    not sysconfig.get_config_var("Py_GIL_DISABLED"), reason="needs a free-threaded interpreter"
)
def test_import_keeps_gil_disabled() -> None:
    assert not sys._is_gil_enabled()
