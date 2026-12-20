#!/usr/bin/env python3
"""Check internal links and anchors in the built book (offline, standard library only).

Usage: python3 book/scripts/check-links.py [build-dir]    (default: book/build)

Every relative link must point to an existing file, and every `#fragment` must match an `id`
in the target page. External (http/https/mailto) links are not fetched.
"""
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urldefrag, urlparse


class Page(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
        self.links = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if "id" in attrs:
            self.ids.add(attrs["id"])
        if tag == "a" and attrs.get("href"):
            self.links.append(attrs["href"])
        if tag == "a" and attrs.get("name"):
            self.ids.add(attrs["name"])


def main() -> int:
    default = Path(__file__).resolve().parent.parent / "build"
    build = Path(sys.argv[1]) if len(sys.argv) > 1 else default
    pages = {}
    for path in sorted(build.rglob("*.html")):
        parser = Page()
        parser.feed(path.read_text(encoding="utf-8"))
        pages[path.resolve()] = parser

    errors = []
    checked = 0
    for path, page in pages.items():
        for href in page.links:
            parsed = urlparse(href)
            if parsed.scheme or href.startswith("//"):
                continue
            target, fragment = urldefrag(href)
            checked += 1
            dest = path if not target else (path.parent / unquote(target)).resolve()
            if dest.is_dir():
                dest = dest / "index.html"
            if dest not in pages and not dest.exists():
                errors.append(f"{path.relative_to(build.resolve())}: missing target {href}")
                continue
            if fragment and dest in pages and fragment not in pages[dest].ids:
                errors.append(f"{path.relative_to(build.resolve())}: missing anchor {href}")

    for error in errors:
        print(error)
    print(f"checked {checked} internal links in {len(pages)} pages: {len(errors)} problem(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
