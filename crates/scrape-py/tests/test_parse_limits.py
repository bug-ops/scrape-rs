"""Limits on attributes per tag and on nodes the parser creates on its own."""

import pytest

from scrape_rs import Soup, SoupConfig

# Needs far more elements than it has tags.
RECREATING = "".join(f"<p><b id={i}></p>" for i in range(64))


def test_limits_have_defaults_and_can_be_set():
    config = SoupConfig()
    assert (config.max_attributes, config.max_extra_nodes) == (1024, 100_000)

    config.max_attributes = 2
    config.max_extra_nodes = 3
    assert "max_attributes=2, max_extra_nodes=3" in repr(config)
    assert SoupConfig(max_attributes=4).max_attributes == 4


def test_too_many_attributes_raises_value_error():
    with pytest.raises(ValueError, match="attributes on a tag at line 2"):
        Soup("<p>\n<a x y z>", SoupConfig(max_attributes=2))

    with pytest.raises(ValueError, match="attributes"):
        Soup.parse_fragment("<a x y z>", config=SoupConfig(max_attributes=2))


def test_too_many_extra_nodes_raises_value_error():
    with pytest.raises(ValueError, match="more than 100 extra nodes"):
        Soup(RECREATING, SoupConfig(max_extra_nodes=100))

    assert Soup(RECREATING).select("b")
