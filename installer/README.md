# Building the Windows packages

From the repository root:

1. Follow [build prerequisites](../docs/BUILD.md) and run `npm ci`.
2. `scripts/build.ps1 -Package`
3. `scripts/build-installer.ps1`

Outputs are in `dist/release-0.4.25`; the unpacked portable app is in `dist/BlackoutNet-0.4.25`. Only explicitly listed public files are packaged, including the MIT LICENSE. User data is never included. MSVC may link the WebView2 loader statically; a DLL is included when present in the binary folder. The published GNU build requires the DLL.

The installer uses NSIS 3.13 (zlib compression) and the full Microsoft WebView2 x64 standalone installer. `dependencies.json` pins download URLs and SHA-256 hashes. The build also verifies the runtime's Microsoft Authenticode signature. Updating the runtime pin requires a fresh download and signature check; do not replace the hash without verification. Official documentation: https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution and https://nsis.sourceforge.io/Docs/.

Silent usage: `Setup.exe /S /MODE=install /DESKTOP=0 /D=C:\chosen\folder` or `/MODE=portable`. `/D` must be last. Settings are never included or migrated automatically. Portable extraction includes the full runtime installer but never executes it. Install mode runs it only when no runtime is registered.

The interactive Finish page has **Launch BlackoutNet** checked by default. Silent setup never launches it. When portable extraction finishes without a registered WebView2 runtime, the checkbox is disabled and the page points to `prerequisites`. The launch callback quotes the executable path and uses the app directory as its working directory.

`scripts/build-installer.ps1 -QA` compiles the same installer with isolated uninstall keys, shortcuts and mutex. It still uses the actual app payload and actual existing runtime detection. Test artifacts stay under `checks`, not among public downloads. Native `--check-package-layout <report.json>` reports paths without loading the controller or touching the network.

The production binaries are unsigned. Signing is a separate release step once a signing identity is available. No publisher certificate is fabricated.
