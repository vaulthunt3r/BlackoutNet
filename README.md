# BlackoutNet

English | [Russian](README.ru.md)

**Local Wi-Fi on Windows without a router or an internet connection to share.**
Experimental beta for compatible Windows adapters, with limited hardware coverage.

BlackoutNet creates a local access point for a phone or another client. Use your
own applications for file transfers, games and local services. BlackoutNet does
not include a file server or configure internet sharing.

## Status: 0.4.25 beta

This release is intended for limited testing. Compatibility with every Wi-Fi
adapter is not guaranteed. Recorded hardware results cover **one PC, two adapters
and one phone**. The phone model and OS version were not recorded.

| Tested configuration | Confirmed behavior | Main limitation |
| --- | --- | --- |
| Windows 11 IoT Enterprise LTSC x64, build 26100 | UI, installer, portable mode, window behavior and software tests | Other Windows editions and builds were not tested separately |
| Ralink/MediaTek MT7601U, USB 148F:7601, driver 5.1.22.0 | Hosted Network start/stop, host address and physical adapter identification | No fresh full client or extended-session test on 0.4.25 |
| Intel Wi-Fi 6 AX201 160MHz, driver 24.70.0.3 | Wi-Fi Direct start/stop; a phone connection with an IP address was confirmed in 0.4.0 | Startup failures have occurred; sustained operation on battery is unconfirmed |

**0.4.25 has passed software tests and native application checks. Hardware network
cycling and phone connectivity were not retested on this version.** Dates,
successful results and failures are documented in the [test matrix](docs/COMPATIBILITY.md).

## Download and run

Open [Releases](https://github.com/vaulthunt3r/BlackoutNet/releases) and choose the
release marked **Pre-release**:

- `BlackoutNet-0.4.25-Setup-x64.exe` — per-user installation or portable extraction;
  includes the offline Microsoft WebView2 installer.
- `BlackoutNet-0.4.25-Portable-x64.zip` — a smaller portable package; WebView2 Runtime
  must be installed separately.
- `SHA256SUMS.txt` — file checksums. Compare with `Get-FileHash <file> -Algorithm SHA256`.

The application and installer are unsigned. Setup accepts Windows 10 x64 and later,
but Windows 10 compatibility has not been tested. ARM64 and x86 builds are not provided.

1. Launch the application and select an available Wi-Fi adapter.
2. Check the network name and password in **Settings → Network**, then click **Start network**.
3. Connect your phone using **Connect/QR** or the phone's Wi-Fi settings.
   A phone warning that the network has no internet is expected for a local network.

If Windows assigned the virtual access point to a different adapter, the preparation
step, enabled by default, may temporarily interrupt your main Wi-Fi connection and
VPN. You can disable it in Network settings, but startup on the selected adapter
may then fail. Hosted Network and hardware preparation require administrator
permission. The normal interface runs without elevation.

## Features

Hosted Network and Wi-Fi Direct backends; adapter selection; QR and password
display; connected clients and available traffic counters; system tray controls;
notifications; automatic startup rules; logs and diagnostics; settings recovery;
and bundled offline help.

## Unverified behavior and missing features

- Long Intel battery sessions, sleep/resume, heavy multi-client use and compatibility
  with other adapter models remain unverified.
- Intel interruptions on battery remain a reported issue. Their cause and a lasting
  fix have not been established. Automatic access-point recovery is not implemented.
- Early Intel tests required adapter recovery before startup; one 0.4.9 crossover
  test required a retry.
- There is no built-in file transfer service, internet gateway, per-client RSSI,
  manual channel selection or guaranteed maximum speed/client count.
- A running access point does not prove that a phone received an address or that
  TCP/UDP traffic works. A ping timeout alone does not prove a client disconnected.

## Documentation

- [Testing and compatibility](docs/COMPATIBILITY.md)
- [Building and testing](docs/BUILD.md)
- [Personal data and reports](PRIVACY.md)
- [Changes in 0.4.25](docs/release-0.4.25.md)
- [Architecture](docs/architecture.md) and [planned work](docs/PUBLIC-ROADMAP.md)
- [Reporting bugs and contributing](CONTRIBUTING.md), [security](SECURITY.md)

The project is licensed under [MIT](LICENSE). Third-party components and fonts
retain their own licenses in [licenses](licenses/README.md).
