---
tags: [sdd, nfr, product]
created: 2026-12-20
status: reverse-engineered
related: ["[[SRS]]", "[[BRD]]", "[[traceability]]"]
---

# NFR: Quality Requirements (ISO/IEC 25010)

Each requirement is defined in the owning capability spec under the same ID. Statements that the project claims but does not measure are flagged in the spec as open questions.

| ISO 25010 characteristic | Count |
|---|---|
| Performance efficiency | 26 |
| Security | 23 |
| Reliability | 20 |
| Compatibility | 12 |
| Usability | 10 |
| Maintainability | 14 |
| Portability | 11 |

## Performance efficiency

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-PERF-NODE-001|NFR-PERF-NODE-001]] | Native batch parallelism | bindings-node |
| [[../bindings-python/spec#NFR-PERF-PY-001|NFR-PERF-PY-001]] | GIL released during batch parsing | bindings-python |
| [[../bindings-python/spec#NFR-PERF-PY-002|NFR-PERF-PY-002]] | Pool cost | bindings-python |
| [[../bindings-wasm/spec#NFR-PERF-WASM-001|NFR-PERF-WASM-001]] | Size budget | bindings-wasm |
| [[../bindings-wasm/spec#NFR-PERF-WASM-002|NFR-PERF-WASM-002]] | Single-threaded | bindings-wasm |
| [[../build-ci/spec#NFR-PERF-CI-001|NFR-PERF-CI-001]] | Cache reuse | build-ci |
| [[../cli/spec#NFR-PERF-CLI-001|NFR-PERF-CLI-001]] | Parallel batch | cli |
| [[../cli/spec#NFR-PERF-CLI-002|NFR-PERF-CLI-002]] | Selectors compiled once | cli |
| [[../dom/spec#NFR-PERF-DOM-001|NFR-PERF-DOM-001]] | Contiguous storage | dom |
| [[../dom/spec#NFR-PERF-DOM-002|NFR-PERF-DOM-002]] | Pre-sized allocation | dom |
| [[../dom/spec#NFR-PERF-DOM-003|NFR-PERF-DOM-003]] | One-byte tag comparison | dom |
| [[../parallel/spec#NFR-PERF-PAR-001|NFR-PERF-PAR-001]] | Scaling claim is unmeasured | parallel |
| [[../parallel/spec#NFR-PERF-PAR-002|NFR-PERF-PAR-002]] | Small-batch overhead | parallel |
| [[../parser/spec#NFR-PERF-PARSE-001|NFR-PERF-PARSE-001]] | Linear parse time | parser |
| [[../parser/spec#NFR-PERF-PARSE-002|NFR-PERF-PARSE-002]] | Pre-sized arena | parser |
| [[../query/spec#NFR-PERF-QRY-001|NFR-PERF-QRY-001]] | Constant-time indexed lookups | query |
| [[../query/spec#NFR-PERF-QRY-002|NFR-PERF-QRY-002]] | Selector parse cost avoided on reuse | query |
| [[../query/spec#NFR-PERF-QRY-003|NFR-PERF-QRY-003]] | Explain latency | query |
| [[../release/spec#NFR-PERF-REL-001|NFR-PERF-REL-001]] | Bundle budget | release |
| [[../simd/spec#NFR-PERF-SIMD-001|NFR-PERF-SIMD-001]] | No speed-up claim | simd |
| [[../simd/spec#NFR-PERF-SIMD-002|NFR-PERF-SIMD-002]] | Allocation-free class helpers | simd |
| [[../soup-api/spec#NFR-PERF-SOUP-001|NFR-PERF-SOUP-001]] | Zero-copy borrowed handles | soup-api |
| [[../soup-api/spec#NFR-PERF-SOUP-002|NFR-PERF-SOUP-002]] | Linear class scans | soup-api |
| [[../soup-api/spec#NFR-PERF-SOUP-003|NFR-PERF-SOUP-003]] | Linear parsing of long line-break runs | soup-api |
| [[../streaming/spec#NFR-PERF-STRM-001|NFR-PERF-STRM-001]] | Memory is bounded by nesting depth and unterminated tokens, not constant | streaming |
| [[../streaming/spec#NFR-PERF-STRM-002|NFR-PERF-STRM-002]] | Throughput benchmarks | streaming |

## Security

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-SEC-NODE-001|NFR-SEC-NODE-001]] | Supply chain | bindings-node |
| [[../bindings-python/spec#NFR-SEC-PY-001|NFR-SEC-PY-001]] | No unsafe, bounded depth | bindings-python |
| [[../bindings-wasm/spec#NFR-SEC-WASM-001|NFR-SEC-WASM-001]] | No unsafe; bounded depth | bindings-wasm |
| [[../build-ci/spec#NFR-SEC-CI-001|NFR-SEC-CI-001]] | Third-party actions are immutable | build-ci |
| [[../build-ci/spec#NFR-SEC-CI-002|NFR-SEC-CI-002]] | Minimal token permissions | build-ci |
| [[../build-ci/spec#NFR-SEC-CI-003|NFR-SEC-CI-003]] | Bootstrap binary is checksum-verified | build-ci |
| [[../build-ci/spec#NFR-SEC-CI-004|NFR-SEC-CI-004]] | No `ring` | build-ci |
| [[../cli/spec#NFR-SEC-CLI-001|NFR-SEC-CLI-001]] | No secret leakage from URLs | cli |
| [[../cli/spec#NFR-SEC-CLI-002|NFR-SEC-CLI-002]] | No HTTPS downgrade | cli |
| [[../cli/spec#NFR-SEC-CLI-003|NFR-SEC-CLI-003]] | Bounded network consumption | cli |
| [[../cli/spec#NFR-SEC-CLI-004|NFR-SEC-CLI-004]] | Comment injection in HTML output | cli |
| [[../cli/spec#NFR-SEC-CLI-005|NFR-SEC-CLI-005]] | PQC status of TLS | cli |
| [[../parallel/spec#NFR-SEC-PAR-001|NFR-SEC-PAR-001]] | Resource exhaustion | parallel |
| [[../parser/spec#NFR-SEC-PARSE-001|NFR-SEC-PARSE-001]] | Resource bound on nesting | parser |
| [[../query/spec#NFR-SEC-QRY-001|NFR-SEC-QRY-001]] | Sanitized selector errors | query |
| [[../query/spec#NFR-SEC-QRY-002|NFR-SEC-QRY-002]] | No unsafe code | query |
| [[../release/spec#NFR-SEC-REL-001|NFR-SEC-REL-001]] | No long-lived publishing credentials | release |
| [[../release/spec#NFR-SEC-REL-002|NFR-SEC-REL-002]] | Provenance | release |
| [[../release/spec#NFR-SEC-REL-003|NFR-SEC-REL-003]] | Pinned actions | release |
| [[../simd/spec#NFR-SEC-SIMD-001|NFR-SEC-SIMD-001]] | Memory safety | simd |
| [[../soup-api/spec#NFR-SEC-SOUP-001|NFR-SEC-SOUP-001]] | Output escaping | soup-api |
| [[../soup-api/spec#NFR-SEC-SOUP-002|NFR-SEC-SOUP-002]] | No unsafe, no secrets, no cryptography | soup-api |
| [[../streaming/spec#NFR-SEC-STRM-001|NFR-SEC-STRM-001]] | Untrusted input needs a caller-side cap | streaming |

## Reliability

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-REL-NODE-001|NFR-REL-NODE-001]] | Shared immutable document | bindings-node |
| [[../bindings-python/spec#NFR-REL-PY-001|NFR-REL-PY-001]] | Free-threading safety | bindings-python |
| [[../bindings-wasm/spec#NFR-REL-WASM-001|NFR-REL-WASM-001]] | Single-threaded sharing | bindings-wasm |
| [[../bindings-wasm/spec#NFR-REL-WASM-002|NFR-REL-WASM-002]] | Panic diagnostics | bindings-wasm |
| [[../build-ci/spec#NFR-REL-CI-001|NFR-REL-CI-001]] | Reproducible tool versions | build-ci |
| [[../build-ci/spec#NFR-REL-CI-002|NFR-REL-CI-002]] | Bounded runtime | build-ci |
| [[../cli/spec#NFR-REL-CLI-001|NFR-REL-CLI-001]] | Partial failure is visible | cli |
| [[../dom/spec#NFR-REL-DOM-001|NFR-REL-DOM-001]] | No unsafe, no recursion on depth | dom |
| [[../dom/spec#NFR-REL-DOM-002|NFR-REL-DOM-002]] | Total navigation | dom |
| [[../parallel/spec#NFR-REL-PAR-001|NFR-REL-PAR-001]] | Panics propagate | parallel |
| [[../parallel/spec#NFR-REL-PAR-002|NFR-REL-PAR-002]] | Determinism | parallel |
| [[../parser/spec#NFR-REL-PARSE-001|NFR-REL-PARSE-001]] | Never panic on input | parser |
| [[../query/spec#NFR-REL-QRY-001|NFR-REL-QRY-001]] | Total over foreign or out-of-range node ids | query |
| [[../query/spec#NFR-REL-QRY-002|NFR-REL-QRY-002]] | Iterative traversal | query |
| [[../release/spec#NFR-REL-REL-001|NFR-REL-REL-001]] | Re-runnable releases | release |
| [[../release/spec#NFR-REL-REL-002|NFR-REL-REL-002]] | Artifact consistency | release |
| [[../simd/spec#NFR-REL-SIMD-001|NFR-REL-SIMD-001]] | Panic freedom | simd |
| [[../soup-api/spec#NFR-REL-SOUP-001|NFR-REL-SOUP-001]] | No panics on foreign node ids | soup-api |
| [[../soup-api/spec#NFR-REL-SOUP-002|NFR-REL-SOUP-002]] | Bounded recursion for parsed documents | soup-api |
| [[../streaming/spec#NFR-REL-STRM-001|NFR-REL-STRM-001]] | No panic from lol_html reuse | streaming |

## Compatibility

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-COM-NODE-001|NFR-COM-NODE-001]] | napi level | bindings-node |
| [[../bindings-python/spec#NFR-COM-PY-001|NFR-COM-PY-001]] | Stable ABI | bindings-python |
| [[../build-ci/spec#NFR-COM-CI-001|NFR-COM-CI-001]] | Warnings are errors | build-ci |
| [[../cli/spec#NFR-COM-CLI-001|NFR-COM-CLI-001]] | Output shape consistency | cli |
| [[../dom/spec#NFR-COM-DOM-001|NFR-COM-DOM-001]] | Zero-cost state markers | dom |
| [[../parallel/spec#NFR-COM-PAR-001|NFR-COM-PAR-001]] | Global pool | parallel |
| [[../parser/spec#NFR-COM-PARSE-001|NFR-COM-PARSE-001]] | HTML5 conformance | parser |
| [[../query/spec#NFR-COM-QRY-001|NFR-COM-QRY-001]] | Forward-compatible enums | query |
| [[../release/spec#NFR-COM-REL-001|NFR-COM-REL-001]] | Semver | release |
| [[../simd/spec#NFR-COM-SIMD-001|NFR-COM-SIMD-001]] | Semantic parity across feature sets | simd |
| [[../soup-api/spec#NFR-COM-SOUP-001|NFR-COM-SOUP-001]] | Forward-compatible API | soup-api |
| [[../streaming/spec#NFR-COM-STRM-001|NFR-COM-STRM-001]] | Rust-only surface | streaming |

## Usability

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-USE-NODE-001|NFR-USE-NODE-001]] | Bundled types | bindings-node |
| [[../bindings-python/spec#NFR-USE-PY-001|NFR-USE-PY-001]] | Typed package | bindings-python |
| [[../bindings-wasm/spec#NFR-USE-WASM-001|NFR-USE-WASM-001]] | TypeScript | bindings-wasm |
| [[../cli/spec#NFR-USE-CLI-001|NFR-USE-CLI-001]] | Pipe-friendly | cli |
| [[../cli/spec#NFR-USE-CLI-002|NFR-USE-CLI-002]] | Stable exit-code contract | cli |
| [[../parser/spec#NFR-USE-PARSE-001|NFR-USE-PARSE-001]] | Typed, source-chained errors | parser |
| [[../query/spec#NFR-USE-QRY-001|NFR-USE-QRY-001]] | Documented public API | query |
| [[../simd/spec#NFR-USE-SIMD-001|NFR-USE-SIMD-001]] | Runnable examples | simd |
| [[../soup-api/spec#NFR-USE-SOUP-001|NFR-USE-SOUP-001]] | Documented API | soup-api |
| [[../streaming/spec#NFR-USE-STRM-001|NFR-USE-STRM-001]] | Documentation | streaming |

## Maintainability

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-MNT-NODE-001|NFR-MNT-NODE-001]] | Lint | bindings-node |
| [[../bindings-python/spec#NFR-MNT-PY-001|NFR-MNT-PY-001]] | Lint and format | bindings-python |
| [[../bindings-wasm/spec#NFR-MNT-WASM-001|NFR-MNT-WASM-001]] | Lint | bindings-wasm |
| [[../build-ci/spec#NFR-MNT-CI-001|NFR-MNT-CI-001]] | Single task interface | build-ci |
| [[../cli/spec#NFR-MNT-CLI-001|NFR-MNT-CLI-001]] | Lint policy | cli |
| [[../dom/spec#NFR-MNT-DOM-001|NFR-MNT-DOM-001]] | Sealed extension points | dom |
| [[../dom/spec#NFR-MNT-DOM-002|NFR-MNT-DOM-002]] | Documented public API | dom |
| [[../parallel/spec#NFR-MNT-PAR-001|NFR-MNT-PAR-001]] | DRY helper | parallel |
| [[../parser/spec#NFR-MNT-PARSE-001|NFR-MNT-PARSE-001]] | Sealed parser trait | parser |
| [[../query/spec#NFR-MNT-QRY-001|NFR-MNT-QRY-001]] | Lint hygiene | query |
| [[../release/spec#NFR-MNT-REL-001|NFR-MNT-REL-001]] | Release timeouts | release |
| [[../simd/spec#NFR-MNT-SIMD-001|NFR-MNT-SIMD-001]] | Honest documentation | simd |
| [[../soup-api/spec#NFR-MNT-SOUP-001|NFR-MNT-SOUP-001]] | Lint hygiene | soup-api |
| [[../streaming/spec#NFR-MNT-STRM-001|NFR-MNT-STRM-001]] | Upstream isolation | streaming |

## Portability

| ID | Title | Spec |
|---|---|---|
| [[../bindings-node/spec#NFR-POR-NODE-001|NFR-POR-NODE-001]] | Platform and runtime matrix | bindings-node |
| [[../bindings-python/spec#NFR-POR-PY-001|NFR-POR-PY-001]] | Platforms | bindings-python |
| [[../bindings-wasm/spec#NFR-POR-WASM-001|NFR-POR-WASM-001]] | Runtimes | bindings-wasm |
| [[../build-ci/spec#NFR-POR-CI-001|NFR-POR-CI-001]] | Cross-platform test coverage | build-ci |
| [[../cli/spec#NFR-POR-CLI-001|NFR-POR-CLI-001]] | Platforms | cli |
| [[../parallel/spec#NFR-POR-PAR-001|NFR-POR-PAR-001]] | Native only | parallel |
| [[../parser/spec#NFR-POR-PARSE-001|NFR-POR-PARSE-001]] | Same behaviour on all targets | parser |
| [[../release/spec#NFR-POR-REL-001|NFR-POR-REL-001]] | Platform matrix | release |
| [[../simd/spec#NFR-POR-SIMD-001|NFR-POR-SIMD-001]] | Portability | simd |
| [[../soup-api/spec#NFR-POR-SOUP-001|NFR-POR-SOUP-001]] | Platform neutrality | soup-api |
| [[../streaming/spec#NFR-POR-STRM-001|NFR-POR-STRM-001]] | Platform | streaming |
