# Testing and compatibility limits

English | [Russian](COMPATIBILITY.ru.md)

Public application package prepared on **8 December 2026**. Version: **0.4.25 beta**.
Documentation updated on 9 December. "Untested" does not mean "does not work".
A successful short test does not establish long-term stability or support for an
entire adapter family.

## Test setup

The recorded hardware results come from one Windows PC. On 8 December, only the
necessary OS and driver metadata was read; this inventory did not change the network.

| Component | Recorded configuration | Limits |
| --- | --- | --- |
| OS | Windows 11 IoT Enterprise LTSC, x64, 10.0.26100 | Cumulative update revision was not recorded; other editions were not tested on hardware |
| Built-in Wi-Fi | Intel(R) Wi-Fi 6 AX201 160MHz; driver 24.70.0.3 dated 2026-07-29 | The same driver version appears in the saved 0.4.20 diagnostics |
| USB Wi-Fi | 802.11n USB Wireless LAN Card, Ralink/MediaTek MT7601U, VID:PID 148F:7601; driver 5.1.22.0 dated 2007-08-14 | VID:PID identifies a hardware type, not a unique serial number; the dongle's retail brand was not recorded |
| Client | One phone | Model, OS and OS version were not recorded; Android/iOS certification cannot be claimed |
| Public binary build | Rust 1.99.1, Windows GNU x64; Node 24.19.0, npm 12.0.2 | Not a Windows ARM64, x86, macOS or Linux test |
| Additional software CI | GitHub `windows-2022`, MSVC x64 | Compilation and software tests only; no Wi-Fi hardware or client testing |

There is no hardware matrix covering multiple independent PCs, routers and phones.
Wi-Fi operation on Windows 10, Windows Server, other Intel drivers and other USB
chipsets remains unconfirmed. A Windows Server CI runner does not establish
wireless compatibility with that platform.

## What was tested

| Version / period | Scenario | Result | What the result does not establish |
| --- | --- | --- | --- |
| 0.4.0, 26 October | Intel Wi-Fi Direct: start from the window, restart from the tray, stop/exit | Confirmed. The user confirmed a phone connection; one client with an IP was recorded. Main Wi-Fi/VPN remained active after completion | Duration, throughput, SMB and operation with the physical router powered off were not measured |
| Early Direct prototype, 26 October | Intel without the USB adapter | Two starts ended in Aborted; after an authorized Intel restart, the next probe succeeded | The cause was not established; this is not evidence of a universal fix |
| 0.4.9 | Ralink Hosted → Intel Direct → Ralink Hosted, with both adapters connected | The final cycle completed. The first recorded Intel attempt failed and the retry succeeded. The AP's physical parent and restoration of other interfaces were checked | Not a first-attempt success; no phone connection test was performed on 0.4.9 |
| 0.4.20 | The same Ralink → Intel → Ralink cycle | All three startup stages passed; AP parent, settings and preservation of other interfaces were checked | No confirmed phone-on-battery or SMB test |
| 0.4.10 | Real notifications for manual Start/Stop in Hosted Network mode | Windows accepted both notifications; no duplicates were observed in the check | Popup visibility and sound were not visually confirmed |
| 0.4.25, 6 December | Rust state, IPC, settings, notifications, command queue and diagnostics | 85 tests: 83 library + one desktop + one Windows diagnostics | Most network scenarios use synthetic snapshots rather than physical interruptions |
| 0.4.25, 6 December | Chromium/Playwright UI | 65 tests, including unknown/failed states, settings recovery and startup path validation | Browser/demo/IPC fixtures do not test radio behavior, DHCP, phones or drivers |
| 0.4.25, 6 December | Install, upgrade from 0.4.24, portable mode and uninstall | 29 checks in an isolated QA installation, including file/profile preservation | Not a clean PC: WebView2 was already installed; another Windows account was not tested |
| 0.4.25, 6 December | Native window and compiled executable | 18 minimize/restore checks and eight smoke assertions, including corrupt JSON and DPAPI failure; bundled UI loaded in WebView2 | Not a hardware network cycle; visible Windows toast delivery was not retested |
| Public rebuild, 8 December | Sanitized GNU binary and packages | 65 UI tests, 32 packaging checks, 18 native window checks, eight native smoke assertions and one targeted Rust fixture test passed | The full local Rust suite, hardware network cycle and phone connection were not rerun |
| First GitHub CI, 8 December | `windows-2022` software checks and MSVC x64 build | UI tests, Rust library/desktop tests, release build and public-tree check passed in 9m 39s | Not a hardware test, clean-machine WebView2 installation test or byte-for-byte reproduction of the GNU release |

The 8 December public package was rebuilt with remapped local build paths and the
project license. A machine-specific test GUID was replaced with a synthetic one.
Network behavior did not change. The preparation-stage report is
[public-validation.json](public-validation.json); the later
[GitHub CI run](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
is recorded separately. The 9 December documentation update does not change the binaries.

## Confirmed within the tested scenarios

- Ralink with the listed driver creates a Hosted Network; Intel uses Direct.
  Hosted Network is not supported by the tested Intel/driver combination.
- Start/stop, physical adapter selection, window/tray behavior, settings and packaging
  are covered by the checks above, subject to their stated limits.
- Phone connectivity and IP assignment were confirmed for Intel in 0.4.0. A host
  DHCP service flag, or an empty flag for Direct, does not confirm a client's lease.
- The Hosted notification fix for `owned=true` has software regression coverage.
  A physical external Ralink interruption was not reproduced again on 0.4.25.

## Known issues and missing features

- Intel interruptions on battery have been reported. Their cause and a lasting fix
  remain unconfirmed. There is no extended-session protocol with phone observations yet.
- Windows or a driver may refuse startup or bind the virtual AP to another adapter.
  Preparation may temporarily interrupt the main Wi-Fi/VPN and cannot guarantee success.
- Automatic recovery, a file server, an internet gateway, manual channel selection,
  transmit-power control and per-client RSSI are not implemented.
- Ralink driver 5.1.38.0 is not a supported configuration: the recorded recovery
  restored 5.1.22.0. Drivers are not included in the release.
- EXE/Setup are unsigned. Byte-for-byte reproducibility and clean-machine installation
  remain unverified. The successful MSVC CI build does not remove those limits.

## Next hardware checks

For Intel and Ralink: extended AC/battery sessions; client IP and application
traffic; repeated adapter switching; sleep/resume; USB/Wi-Fi removal; router loss;
and multiple clients. Record the application, OS and driver versions, power source,
duration and separate PC/phone observations. Do not publish raw machine reports.

Sanitized supporting evidence: [test-evidence.json](test-evidence.json).
