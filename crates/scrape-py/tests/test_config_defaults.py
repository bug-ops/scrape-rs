"""The defaults that the signature of SoupConfig shows are those of the core (#385)."""

import inspect

from scrape_rs import SoupConfig


def test_signature_defaults_match_the_configuration():
    config = SoupConfig()
    parameters = inspect.signature(SoupConfig).parameters

    assert {name: p.default for name, p in parameters.items()} == {
        name: getattr(config, name) for name in parameters
    }
    assert set(parameters) == {
        "max_depth",
        "strict_mode",
        "preserve_whitespace",
        "include_comments",
        "max_attributes",
        "max_extra_nodes",
    }
