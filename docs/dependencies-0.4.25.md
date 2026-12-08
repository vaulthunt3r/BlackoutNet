# Dependency review — 0.4.25 beta

Checked on 6 December 2026. Raw reports are retained privately and are not part
of the public source archive. Sanitized counts are in `docs/public-validation.json`.

The locked dependency changes are tokio 1.54.0 → 1.54.1, url 2.5.8 → 2.5.9,
and form_urlencoded 1.2.2 → 1.2.3. The fresh OSV query covered 254 reachable
registry packages for `x86_64-pc-windows-gnu`, with default features and build
dependencies. It no longer reports the former tokio/url advisories. npm audit,
including development dependencies, reports zero known vulnerabilities.

## Remaining records

- **chrono 0.4.45 — RUSTSEC-2026-0543:** an unmaintained-package notice, not an
  assertion of an exploitable flaw in this app. Migration is a separate task:
  inventory local/UTC formatting and persisted timestamps, choose a maintained
  replacement, and verify log formatting, filenames and clock-boundary behavior.
  Updating patch versions alone does not resolve the maintenance notice.
- **cookie 0.18.2 — RUSTSEC-2026-0594 / GHSA-8wcq-xq25-7fhm:** the two records
  describe the same private-cookie nonce reuse after Unix process forking. The
  advisory explicitly excludes Windows applications. In this resolved Windows
  build, cookie has no enabled features, including no `private` feature. This
  finding is not applicable to the current target and feature set. Reassess if
  the platform or features change; it is not a blanket exception for cookie.

Sources: [chrono notice](https://osv.dev/vulnerability/RUSTSEC-2026-0543),
[cookie advisory](https://osv.dev/vulnerability/RUSTSEC-2026-0594).
The private report retains the full returned advisory records and resolved versions.
These checks cover published dependency advisories, not a complete security audit.
