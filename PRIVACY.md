# Personal data

English | [Russian](PRIVACY.ru.md)

The public repository contains source code, synthetic tests and sanitized
summaries. It excludes working settings, backups, password QR codes, actual device
MAC/IP addresses, computer and user names, network profiles, Windows event records,
dumps, stored browser data and local reports.

The application stores settings locally: an installed copy uses the user profile,
and a portable copy uses `data` beside the executable. Windows DPAPI protects the
password for the current account. Password encryption does not make the entire
`settings.json` safe to publish: it still contains the network name, selected
adapters and custom labels.

Local logs and diagnostic reports may contain paths, SSIDs, device addresses,
interface information, power state and Windows events. The application masks the
known password, but it is not a general-purpose anonymizer. Reports are not sent
automatically; review them before sharing them manually.

A public issue normally needs only the application version, Windows edition/build,
Wi-Fi model, driver version, Hosted/Direct mode, power source, steps and error text.
Do not attach `data`, `checks`, a full log, a QR code, a password screenshot or a
Windows export without first removing identifiers. Replace MAC/IP/SSID values
with consistent labels such as "client A", "network A" and "adapter A".

Setup preserves user data during upgrades and uninstallation. Removing the program
does not remove its settings and logs.

Public builds remap local Rust build paths. Checks cover ZIP contents and local
paths/known identifiers in source files and binaries. Pattern matching cannot
guarantee detection of every possible personal datum, so raw machine materials
are excluded using an explicit public-file allowlist.
