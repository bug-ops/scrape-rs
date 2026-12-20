---
tags: [sdd, constitution]
created: 2026-12-20
status: reverse-engineered
related: ["[[BRD]]", "[[SRS]]", "[[NFR]]"]
---

# Constitution: scrape-rs Engineering Principles

Derived from `Cargo.toml` workspace lints, `CLAUDE.md`, `.claude/rules/*`, `clippy.toml`, `rustfmt.toml`, `deny.toml`.

| # | Principle | Source |
|---|-----------|--------|
| P1 | No `unsafe` code | `[workspace.lints.rust] unsafe_code = "deny"` |
| P2 | No `unwrap`/`expect` outside tests; no bare `allow` | clippy `unwrap_used`, `expect_used`, `allow_attributes_without_reason` |
| P3 | All public items documented | `missing_docs = "warn"` |
| P4 | Pedantic and nursery clippy clean, warnings are errors in CI | `RUSTFLAGS=-D warnings` in `ci.yml` |
| P5 | Illegal states unrepresentable: typestate `Building -> Queryable -> Sealed`, sealed traits, `#[non_exhaustive]` config and errors | `dom/state.rs` |
| P6 | Bindings wrap `scrape-core` only and keep API parity | CLAUDE.md |
| P7 | All tasks run through mise; CI runs the same tasks | `.config/mise/config.toml` |
| P8 | Conventional Commits; breaking changes recorded in CHANGELOG | `.claude/rules/commits-and-issues.md` |
| P9 | Third-party actions pinned by SHA | `ci.yml`, `release.yml` |
| P10 | Post-quantum cryptography required for any TLS or crypto use; `ring` banned | `deny.toml`, user rules |
| P11 | Specs and tasks are updated in the PR that ships the change | user rules |
