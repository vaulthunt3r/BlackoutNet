# Planned work

English | [Russian](PUBLIC-ROADMAP.ru.md)

Version 0.4.25 fixes state handling and notifications, moves engine waits outside
the controller lock, and adds settings recovery and startup path validation.

The next priority is hardware reliability: Intel on battery, Ralink, actual phone
IP assignment and traffic, repeated adapter switching, sleep/resume and USB changes.
Then add bounded, optional recovery after interruptions, with understandable logs.

The [first GitHub CI run](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
passed on 8 December 2026, including an MSVC x64 release build. Before stable 1.0,
independent hardware testing on another PC, clean-Windows WebView2 installation,
multiple-account checks, a signing strategy and migration away from the unmaintained
chrono dependency are still needed.

Device history, a CLI and convenient access to local services are possible later
extensions. These are plans, not features promised by the current beta.
