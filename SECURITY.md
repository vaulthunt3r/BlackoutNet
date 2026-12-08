# Security

BlackoutNet is an experimental Windows beta. It uses an unelevated desktop UI,
a same-user local IPC channel and a separate engine that requests elevation when
required. Settings passwords use Windows account DPAPI. This is not a security
certification and does not establish that every driver or host is safe.

Supported security-report target: the latest beta. Older binaries are not
maintained as separate release lines. Dependency reviews are dated snapshots:
see [dependencies-0.4.25.md](docs/dependencies-0.4.25.md).

If the repository has GitHub private vulnerability reporting enabled, use
**Security → Report a vulnerability**. If it is unavailable, open an issue with
only a request for a private reporting channel. Do not post credentials,
private network identifiers, raw diagnostic archives or exploit details publicly.
No private email address or guaranteed response deadline is specified.

Published EXE and installers are unsigned. Verify their SHA-256 manifest.
Third-party software retains its own licenses and security update lifecycle.
