# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.4.x   | :white_check_mark: |
| < 0.4   | :x:                |

## Reporting a Vulnerability

We take security vulnerabilities seriously. If you discover a security issue, please report it responsibly.

### How to Report

1. **Do NOT** open a public GitHub issue for security vulnerabilities
2. Report it privately through [GitHub private vulnerability reporting](https://github.com/bug-ops/scrape-rs/security/advisories/new)
3. Include as much detail as possible:
   - Description of the vulnerability
   - Steps to reproduce
   - Potential impact
   - Suggested fix (if any)

### What to Expect

- **Acknowledgment**: Within 48 hours of your report
- **Initial Assessment**: Within 7 days
- **Resolution Timeline**: Depends on severity
  - Critical: 7 days
  - High: 14 days
  - Medium: 30 days
  - Low: 90 days

### Disclosure Policy

- We follow coordinated disclosure practices
- Security advisories will be published via GitHub Security Advisories
- Credit will be given to reporters (unless anonymity is requested)

## Parsing Untrusted Input

HTML parsing is limited by default to a nesting depth of 512, 1024 attributes per tag and 100000 extra nodes, and the streaming parser to 64 MiB of memory. Input size and parse time are not limited, so bound the size of what you accept. Selectors with `:has()` can take more than quadratic time: weigh that before you accept selectors from users. Serialized output (`to_html()`) is not sanitized. See [Configuration](https://bug-ops.github.io/scrape-rs/intermediate/configuration.html).

## Security Measures

### Dependency Auditing

We use `cargo-deny` to audit dependencies for:
- Known vulnerabilities (RustSec Advisory Database)
- Unmaintained crates
- License compliance

### Code Security

- `scrape-core` and `scrape-cli` contain no unsafe code, enforced by `#![forbid(unsafe_code)]`
- The binding crates rely on the unsafe code that PyO3, napi-rs and wasm-bindgen generate; their own sources contain none
- The parser and the selector engine are fuzzed on pull requests and weekly
- All PRs require passing security audit
- Dependencies are regularly updated

### CI/CD Security

- Trusted publishing for releases (no stored credentials)
- Workflows read the repository only, unless a job needs more; in the release workflow only publish and attestation jobs can request an OIDC token, and they build nothing
- Release artifacts are built without restored caches
- Dependabot version updates wait seven days (security updates and manual updates do not), and updates of GitHub Actions are merged by a person

### Verifying release downloads

The CLI archives on the GitHub release page carry a build provenance attestation:

```bash
gh attestation verify scrape-linux-x86_64.tar.gz --repo bug-ops/scrape-rs
```

The attestation is signed with a classical (not post-quantum) algorithm; see [#428](https://github.com/bug-ops/scrape-rs/issues/428).

## Scope

This security policy applies to:
- `scrape-core` (Rust library)
- `scrape-cli` (the `scrape` command)
- `scrape-py` (Python bindings)
- `@fast-scrape/node` (Node.js bindings)
- `@fast-scrape/wasm` (WebAssembly bindings)

## Out of Scope

- Vulnerabilities in dependencies (report upstream)
- Issues in example code or documentation
- Theoretical attacks without proof of concept
