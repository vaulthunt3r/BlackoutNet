# Bug reports and contributions

English | [Russian](CONTRIBUTING.ru.md)

Before opening an issue, check the [test matrix](docs/COMPATIBILITY.md). Include
the exact application version, Windows edition/build, adapter model and driver,
network mode, power source and reproduction steps. Report access-point startup,
client IP assignment and application traffic as separate observations. Mark
unknown results as untested.

Do not publish working settings, QR codes, passwords or raw reports. Read
[PRIVACY.md](PRIVACY.md). For vulnerability reports, follow [SECURITY.md](SECURITY.md).

The source must build using [BUILD.md](docs/BUILD.md). A pull request should explain
the behavior before and after the change, checks performed and hardware scenarios
that remain untested. Use synthetic regression fixtures with fictional identifiers
instead of copies of machine diagnostics. Network tests must not silently disable
Wi-Fi or change drivers.

Contributions are accepted under MIT. Preserve third-party notices.
