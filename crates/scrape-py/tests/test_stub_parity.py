"""Acceptance test for #276: the type stub declares every runtime export."""

import ast
from pathlib import Path

import pytest

import scrape_rs

STUB = Path(__file__).parent.parent / "python" / "scrape_rs" / "__init__.pyi"


def stub_declarations():
    """Map each top-level stub name to the member names it declares."""
    declarations = {}
    for node in ast.parse(STUB.read_text(encoding="utf-8")).body:
        if isinstance(node, ast.ClassDef):
            declarations[node.name] = {
                member.name if hasattr(member, "name") else member.target.id
                for member in node.body
                if isinstance(member, ast.FunctionDef | ast.AnnAssign)
            }
        elif isinstance(node, ast.FunctionDef):
            declarations[node.name] = set()
        elif isinstance(node, ast.AnnAssign):
            declarations[node.target.id] = set()
    return declarations


def test_stub_declares_every_export():
    assert sorted(set(scrape_rs.__all__) - stub_declarations().keys()) == []


@pytest.mark.parametrize(
    "name",
    [
        "CompiledSelector",
        "EncodingReport",
        "Soup",
        "SoupConfig",
        "StreamingComment",
        "StreamingDoctype",
        "StreamingDocumentEnd",
        "StreamingElement",
        "StreamingEndTag",
        "StreamingPassThrough",
        "StreamingSoup",
        "Tag",
    ],
)
def test_stub_declares_every_public_member(name):
    runtime = {member for member in dir(getattr(scrape_rs, name)) if not member.startswith("_")}

    assert sorted(runtime - stub_declarations().get(name, set())) == []
