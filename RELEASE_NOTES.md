# BlackoutNet 0.4.25 beta

English | [Russian release notes](https://github.com/vaulthunt3r/BlackoutNet/blob/main/RELEASE_NOTES.ru.md)

Local Wi-Fi on a compatible Windows PC without a router or an internet connection
to share. This release is intended for limited testing.

## Changes

- Fixed Hosted Network stop notifications when `owned=true` remains set.
- Separated Running, Stopped, Starting, Stopping, Unknown and Failed states;
  failed readings preserve the last confirmed data.
- Moved engine waits outside the controller lock and serialized window/tray actions.
- Added recovery of previous settings, replacement of an unreadable DPAPI password
  and an explicit reset option.
- Validate the full startup path and allow explicit reassignment to the current copy.
- Updated tokio/url and added the MIT license and public documentation.
- Rebuilt the public package on 8 December 2026 with remapped local build paths.
  User settings, machine diagnostics and test-host screenshots are excluded.
- English is the default documentation language. Russian documentation is available
  in separate `.ru.md` files. This documentation update does not change the binaries.

## Test setup and results

One PC: **Windows 11 IoT Enterprise LTSC x64, build 26100**.

| Adapter | Driver | Mode |
| --- | --- | --- |
| Ralink/MediaTek MT7601U | 5.1.22.0 | Hosted Network |
| Intel Wi-Fi 6 AX201 | 24.70.0.3 | Wi-Fi Direct |

One phone was used; its model and OS version were not recorded. A phone connection
with an assigned IP was confirmed on Intel in **0.4.0**. The Ralink → Intel → Ralink
cycle passed in **0.4.20**; Intel required a retry in 0.4.9. These historical results
are not a hardware retest of 0.4.25.

The public rebuild passed **65 UI tests, 32 packaging checks, 18 native window
checks, eight native smoke assertions and one targeted Rust fixture test**. The
full 85-test Rust suite passed on 6 December; that full local suite was not rerun
on 8 December. Portable contents and the extracted Setup payload were compared
with the validated executable.

The [first GitHub CI run](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
also passed on `windows-2022` in **9 minutes 39 seconds**: UI tests, Rust
library/desktop tests, an MSVC x64 release build and a public-source-tree check.
This is additional software validation, not hardware certification. The package
validation JSON records the earlier preparation-stage results.

## Limitations

- Intel battery interruptions are not considered fixed. Long sessions, sleep/resume,
  USB changes, multiple clients and other PCs/drivers require further testing.
- Hardware network cycling and phone connectivity were not retested on 0.4.25.
- Windows 10, ARM64 and x86 are untested. Automatic access-point recovery and a
  built-in file server are not implemented.
- Adapter preparation may temporarily interrupt the main Wi-Fi connection and VPN.
- The EXE and Setup are **unsigned**. WebView2 installation on a clean PC remains untested.

## Downloads

- **Setup x64** — installation or portable extraction; includes offline WebView2.
- **Portable x64 ZIP** — requires a separately installed WebView2 Runtime.
- **Source ZIP** — sanitized source code, with English documentation and separate Russian translations.
- **SHA256SUMS.txt** — verify downloads with `Get-FileHash <file> -Algorithm SHA256`.

[Compatibility matrix](https://github.com/vaulthunt3r/BlackoutNet/blob/main/docs/COMPATIBILITY.md)
· [Validation results](https://github.com/vaulthunt3r/BlackoutNet/blob/main/docs/public-validation.json)
· [Build instructions](https://github.com/vaulthunt3r/BlackoutNet/blob/main/docs/BUILD.md)
