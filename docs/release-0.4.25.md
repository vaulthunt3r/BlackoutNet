# BlackoutNet 0.4.25 beta — State and recovery fixes

Public package prepared on 8 December 2026 under the MIT license. Local Rust
build paths were remapped and machine-specific test identifiers replaced.
No personal settings, diagnostic archives or test-host screenshots are included.
The program's network behavior is unchanged from the 6 December beta.

Hardware coverage is narrow: one Windows 11 IoT Enterprise LTSC x64 PC (build
26100), Ralink/MediaTek MT7601U with driver 5.1.22.0, and Intel AX201 with driver
24.70.0.3. A phone connection with an assigned IP was confirmed for Intel in
0.4.0; the phone model/OS were not recorded. The Ralink → Intel → Ralink cycle
passed on 0.4.20. One earlier 0.4.9 Intel attempt failed before a retry succeeded.
Hardware start/stop and phone connectivity were not rerun on 0.4.25.

This beta addresses the first stage of the December 6 audit roadmap.

- **Hosted Network interruptions:** a confirmed stop now triggers one notification
  even when the backend still owns the Hosted Network session. Two successful
  readings are required; a query failure does not count as a stopped network.
- **Honest network status:** Running, Stopped, Starting, Stopping, Unknown and Failed
  are separate states. A failed reading retains the last confirmed network,
  devices and traffic totals. The UI marks old data, hides connection details and
  prevents startup or adapter changes until the state is confirmed again.
- **Responsive controls:** engine requests, permission waits and status queries
  run outside the controller state lock. Main-window and tray commands use the
  same serialized gate. Pending operations and errors remain visible.
- **Settings recovery:** restore a readable previous settings file, replace an
  unreadable Windows-account password while keeping other preferences, or reset
  after explicit confirmation. Recovery saves an exact separate copy of the
  original and preserves the existing backup. Review settings before starting.
- **Windows startup:** the full executable path and background argument are
  checked. If the entry points to another copy, use **Window & startup → Use this
  copy at sign-in** to replace it explicitly. It is not silently removed.
- Updated **tokio 1.54.1**, **url 2.5.9** and **form_urlencoded 1.2.3**. The full
  Windows dependency audit no longer reports the previous tokio/url advisories.
  The remaining chrono maintenance notice is tracked separately. The cookie
  private-cookie fork advisory does not apply to this Windows build; its private
  feature is disabled. The source-tree review is `docs/dependencies-0.4.25.md`.

Regression coverage includes the real Hosted ownership shape, query failures,
lost IPC contact, readable state during slow commands, serialized commands,
recovery with corrupt JSON or an unreadable protected password, mismatched
startup paths, and the corresponding dashboard controls.

Validation on 6 December: 85 Rust tests (83 library, one desktop, one Windows
diagnostics), 65 browser UI tests, 29 packaging checks, 18 native window checks,
and eight native smoke assertions. Installation/upgrade/uninstall checks used
an isolated QA copy; the actual installed profile was unchanged. Native UI
loading used the bundled assets in WebView2, without a development server.

The public rebuild on 8 December passed all 65 UI tests, 32 packaging checks,
18 native window checks and eight native smoke assertions. The changed synthetic
adapter fixture passed its targeted Rust test; the full Rust suite above was not
rerun. Hardware start/stop and phone connectivity were not retested.

This is still a beta. Long Intel AX201 battery sessions, real-device dropout and
sleep/resume testing belong to roadmap stage 2 and are not established by these
tests. Automatic network recovery is not included. The app and installer remain
unsigned. No drivers or power policies are changed by this release.

Setup supports per-user installation and portable extraction. Installed updates
preserve settings. Setup includes an offline WebView2 installer; the smaller
portable ZIP requires an installed WebView2 runtime. Do not copy another user's
protected password into a new Windows account; use settings recovery instead.
