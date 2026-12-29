---
tags: [sdd, delta, dom]
created: 2026-12-29
status: merged
related: ["[[../../spec]]"]
---

# dom: streaming-xml-backlog

## MODIFIED

### FR-DOM-004: Node kinds

**Old**: THE SYSTEM SHALL represent every node as one of `NodeKind::Element { tag_id, name, namespace, attributes }` (`namespace` is `Namespace::{Html, Svg, MathMl}`, `attributes` is `Attributes`: unique names in source order, the first occurrence wins), `NodeKind::Text { content }` or `NodeKind::Comment { content }`.

**New**: THE SYSTEM SHALL represent every node as one of `NodeKind::Element { tag_id, name, namespace, attributes }` (`namespace` is `Namespace::{Html, Svg, MathMl, Xml}`, every element of an XML document being in `Xml`; `attributes` is `Attributes`: unique names in source order, the first occurrence wins), `NodeKind::Text { content }` or `NodeKind::Comment { content }`.
