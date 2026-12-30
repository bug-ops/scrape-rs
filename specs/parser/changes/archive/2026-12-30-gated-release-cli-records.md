---
tags: [sdd, delta, parser]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# parser: gated-release-cli-records

## MODIFIED

### FR-PARSE-041: Attributes per tag

**Old**: WHEN a start or end tag of an HTML document or fragment has more than `config.max_attributes` attributes THE SYSTEM SHALL fail with `TooManyAttributes { max_attributes, line }`, without reading the rest of the input. A tag of at most that many distinct attributes is accepted when it is no longer than twice the limit in bytes; in a longer tag repeated names count too. Text, comments, raw text and attribute values that look like tags SHALL NOT count.

**New**: WHEN a start or end tag of an HTML document or fragment has more than `config.max_attributes` attributes THE SYSTEM SHALL fail with `TooManyAttributes { max_attributes, line }`, without reading the rest of the input. A tag of at most that many distinct attributes is accepted when it is no longer than twice the limit in bytes; in a longer tag repeated names count too. Text, comments, raw text, attribute values and CDATA sections of SVG or MathML content that look like tags SHALL NOT count, also after a NUL character; `<![CDATA[` in HTML content stays a bogus comment.
