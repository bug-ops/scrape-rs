"""Shared text, byte and selector cases in Python (#363, #364, #365, #370, #371)."""

import json
from pathlib import Path

import pytest

from scrape_rs import Soup, SoupConfig

SHARED = Path(__file__).parents[3] / "tests" / "shared"
FILES = [
    json.loads((SHARED / name).read_text(encoding="utf-8"))
    for name in ("io_cases.json", "io_cases_holdout.json")
]
CASES = {section: [case for file in FILES for case in file[section]] for section in FILES[0]}


def by_id(case):
    return case["id"]


@pytest.mark.parametrize("case", CASES["text"], ids=by_id)
def test_text_case(case):
    soup = Soup(case["html"], config=SoupConfig(include_comments=case["include_comments"]))
    target = soup if case["selector"] is None else soup.find(case["selector"])

    assert target.get_text(case["separator"], case["strip"]) == case["expected"]


@pytest.mark.parametrize("case", CASES["bytes"], ids=by_id)
def test_byte_case(case):
    soup = Soup.from_bytes(bytes.fromhex(case["hex"]), case["label"], fallback=case["fallback"])
    encoding = soup.encoding
    actual = {
        "text": soup.text,
        "encoding": encoding.name,
        "source": encoding.source,
        "had_replacements": encoding.had_replacements,
    }

    assert actual == case["expected"]


@pytest.mark.parametrize("case", CASES["select"], ids=by_id)
def test_select_case(case):
    soup = Soup(case["html"])
    if case["expected"] is None:
        with pytest.raises(ValueError):
            soup.find_all(case["selector"])
    else:
        assert [tag.get("id") for tag in soup.find_all(case["selector"])] == case["expected"]
