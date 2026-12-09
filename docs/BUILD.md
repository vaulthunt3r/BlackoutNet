# Building and testing

English | [Russian](BUILD.ru.md)

The source targets Windows x64. The public binary was built with Rust 1.99.1 for
`x86_64-pc-windows-gnu`, using Node 24.19.0 / npm 12.0.2. Dependency versions are
locked in Cargo.lock and package-lock.json. Byte-for-byte reproducibility is not claimed.

## Standard Windows environment

Install Rust/rustup, Node.js 24.19.0, Microsoft C++ Build Tools with **Desktop
development with C++**, the Windows SDK and WebView2 Runtime. See the
[Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows).
`rust-toolchain.toml` pins Rust 1.99.1. MSVC x64 is the recommended developer target.
The [first GitHub CI run](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
passed on `windows-2022` on 8 December, including an MSVC release build. This checks
the source build and software tests, not Wi-Fi hardware compatibility.

```powershell
npm ci
npx playwright install chromium
npm test
cargo test --locked --lib --bin blackoutnet
./scripts/build.ps1 -Package
./scripts/build-installer.ps1
```

Run these commands from the repository root in PowerShell 7. `build.ps1` uses tools
from PATH and does not require a private compiler installation. For GNU, pass
`-Target x86_64-pc-windows-gnu` after installing that target and MinGW-w64. The native
application is Windows-only; Linux/macOS builds are not supported here.

`npm test` builds the frontend and runs Playwright. It uses Playwright's Chromium
by default. `BLACKOUTNET_TEST_BROWSER` specifies an explicit browser path; a local
`.tools/playwright` installation is used only when present.

## Packages

`build.ps1 -Package` creates a portable ZIP and unpacked application directory in
`dist`. `build-installer.ps1` downloads NSIS and Microsoft WebView2 using the pinned
URLs and SHA-256 hashes in `installer/dependencies.json`, checks the Microsoft
signature and builds Setup. The first run needs network access; the WebView2
package is large.

MSVC can link the WebView2 loader statically; GNU requires `WebView2Loader.dll`
beside the executable. Packaging includes that DLL when it is present in the binary
directory. Package contents are explicitly listed. Private settings and reports
are not copied. Keep the project LICENSE and third-party notices in the distribution.

Changing the WebView2 pin requires checking its source, hash and signature rather
than merely replacing a version number. Packages are unsigned in this beta.

## Validation limits

- Rust library/desktop and Playwright tests mostly use synthetic inputs. They do
  not create a real access point.
- `cargo test --locked` additionally collects read-only Windows diagnostics under
  the ignored `checks/windows-diagnostics` directory. These files may contain personal data.
- `scripts/check-packaging.ps1` checks installation, upgrade, portable mode and
  uninstallation locally. It requires both regular and `-QA` installers, an existing
  WebView2 installation and unpacked 0.4.24 in `dist/BlackoutNet-0.4.24`, or an explicit
  `-PreviousDistributionRoot`. It creates test shortcuts and a Windows uninstall entry.
- `scripts/check-public-tree.mjs` checks the public file set. It does not replace
  manual review of messages, screenshots and archives.
- `.github/workflows/checks.yml` runs software checks and a build, has read-only
  repository permissions and does not publish releases automatically. The initial
  run passed; later changes need their own check results.

Hardware coverage and untested scenarios: [COMPATIBILITY.md](COMPATIBILITY.md).
