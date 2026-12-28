"""Acceptance tests for #365 in Python: separator and strip options."""

from scrape_rs import Soup

HTML = "<ul>\n <li> one <b>x</b></li>\n <li></li>\n</ul>"


def test_get_text_on_soup_and_tag():
    soup = Soup(HTML)
    ul = soup.find("ul")
    for target in (soup, ul):
        assert target.get_text("|", True) == "one|x"
        assert target.get_text(separator="|", strip=True) == "one|x"
    assert ul.get_text(separator="|") == " one |x"
    assert ul.get_text(strip=True) == "onex"
    assert ul.get_text() == ul.text
