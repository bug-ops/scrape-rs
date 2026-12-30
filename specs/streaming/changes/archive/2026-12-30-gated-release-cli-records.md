---
tags: [sdd, delta, streaming]
created: 2026-12-30
status: merged
related: ["[[../../spec]]"]
---

# streaming: gated-release-cli-records

## MODIFIED

### FR-STRM-022: Removal

**Old**: WHEN `remove()` is called, THE SYSTEM SHALL drop the element and its content; WHEN `remove_and_keep_content()` is called, THE SYSTEM SHALL drop only the start/end tags.

**New**: WHEN `remove()` is called, THE SYSTEM SHALL drop the element and its content; WHEN `remove_and_keep_content()` is called, THE SYSTEM SHALL drop only the start/end tags. An element that can have content and has no end tag of its own is an error (FR-STRM-037).

### FR-STRM-026: Feature gating and error variants

**Old**: WHERE the `streaming` feature is disabled, THE SYSTEM SHALL not compile the module nor the `InvalidStreamingState`, `HandlerError`, `Streaming` and `StreamingMemoryLimit` variants of `Error`. The feature enables `lol_html` and `encoding_rs`.

**New**: WHERE the `streaming` feature is disabled, THE SYSTEM SHALL not compile the module nor the `InvalidStreamingState`, `HandlerError`, `Streaming`, `StreamingMemoryLimit` and `MissingEndTag` variants of `Error`. The feature enables `lol_html` and `encoding_rs`.

### FR-STRM-037: Elements without an end tag

**Old**: THE SYSTEM SHALL NOT infer optional end tags: a non-void element written without its own stays open until the end tag of an enclosing element or the end of input, and `set_inner_content`, `replace` and `remove` drop the following siblings too. Nothing reports this. At the end of input `append` and `after` content is lost; at an enclosing end tag `append` content is written before that tag and `after` content behind it, `replace`, `remove` and `remove_and_keep_content` delete that tag, and one end tag makes these changes for one element only (the outermost one it closes that was edited with one of those five). `before`, `prepend` and void elements are not affected. The documentation of the core and binding element types and the book SHALL state this.

**New**: THE SYSTEM SHALL NOT infer optional end tags. WHEN `append`, `after`, `set_inner_content`, `replace`, `remove` or `remove_and_keep_content` is made on an element that can have content, and an end tag of another name closes it, THE SYSTEM SHALL fail that `write` with `Error::MissingEndTag { tag_name }`; IF the input ends inside the element THEN `end` SHALL return the same error. The stream is unusable afterwards and the output already passed to the sink is incomplete. `before`, `prepend`, attribute edits, void elements and self-closing foreign elements are allowed. Two limits SHALL be documented and hold: only the names of tags are compared, so an element that HTML closed before its literal end tag is not detected (`p: remove()` on `<p>x<div>keep</div></p>z` gives `z` without an error); nothing is checked after a switch to pass-through, where `passed_through` is the only signal. Python raises `RuntimeError`; Node.js and WASM throw `Error`; the message names the tag.
