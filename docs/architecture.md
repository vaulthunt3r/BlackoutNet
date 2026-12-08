# Architecture, 0.4

## Boundaries

- `src/lib.rs`: UI-independent Windows network code, controller, traffic, settings,
  automation and local IPC. Hardware guards from 0.2.3 stay in `network.rs/topology.rs`.
- `src/desktop.rs`: Tauri window lifecycle, tray and deduplicated asynchronous shutdown.
- `ui`: React/TypeScript, vendored free React Bits and application-specific primitives.
- The bundled pixel UI adapts free React Bits components and uses local assets.
- Visibility and connection events use window-scoped listeners. Only state refresh
  is global; hiding the quick panel must not suspend the main window's React updates.
- `--engine`: same executable in native-only mode. Hosted Network requires elevation;
  Direct runs unelevated. A stopped engine is replaced before switching to a mode that
  requires more privileges. Holds WLAN/WinRT objects independently of the WebView.
  No HTML is loaded here. IPC v4 distinguishes backends and reports PID/privilege state.
- `src/direct.rs`: autonomous GO plus legacy AP, persistent ConnectionListener and
  confirmed WiFiDirectDevice objects on the network worker's MTA. Pending handshakes
  have individual timeouts and do not block Stop. AP lifetime has no time limit or
  upstream connectivity condition. Only Stop, exit or Windows termination ends it.
- Direct interface attribution uses endpoint addresses or a newly activated Direct
  interface, then verifies the physical PnP ancestor. Unknown IP/parent/MAC are not
  fabricated. Driver capability reporting is read-only, outside controller locks.
- Local named pipe: current-user SID DACL, medium mandatory integrity for cross-elevation
  access, remote clients rejected, first-instance protection, bounded JSON frames,
  timeouts, explicit command allowlist. No shell commands or user-selected file paths.
- Secrets are sent only over this local channel or on an explicit credential request;
  ordinary state snapshots omit the password. DPAPI remains per Windows account.

The UI and engine must run as the same Windows account. A system service would require
a different storage owner, explicit policy/authorization, installation/removal, and
testing the WLAN session in Session 0. This release does not install such a service.

## Source of truth and automation

The controller owns configuration, recent traffic and automation choices. The engine
reports real snapshots plus monotonically sequenced bounded log entries. Before it is
started, a read-only WLAN worker supplies state. The tray and React call the same controller.
The legacy version's mutex prevents concurrent control by both releases.

Windows NLM connectivity and AC/DC power state are independent. A pure rule engine
debounces disconnection, merges simultaneous conditions, suppresses repeats and honours
manual stop. Each rule is Off, Ask or Auto; older settings never migrate into Auto.
Privileges for Auto are prepared when opting in or starting the desktop app, never
at the power/connectivity event. Shutdown suppresses new starts. Optional adapter
preparation may temporarily reconnect competing WLAN interfaces, with recovery;
it does not change drivers, sleep policy or Internet-sharing settings.

In 0.4.25, commands are prepared and applied under the controller state lock,
with engine calls outside it. A separate operation gate serializes writers.
State reads remain available while an engine request waits. Running, Stopped,
Starting, Stopping, Unknown and Failed are distinct; failed reads retain the last
confirmed snapshot and prevent unsafe configuration changes. Settings recovery
archives the original file and keeps the previous backup. Autostart checks the
complete command for the current executable, not merely the registry value name.

## Validation and next work

Validate Rust unit tests, a real local named-pipe round trip, frontend behavioural tests,
production builds, native WebView rendering and a real phone connection separately.
Demo UI tests are not hardware validation. Never infer DHCP success from AP activation.

Separate future work: service installation and Session 0 validation, secure settings
migration for that identity, and recovery after USB removal/suspend. Direct hardware
validation and phone connection results are recorded separately from UI/unit tests.

Source references: https://v2.tauri.app/learn/system-tray/,
https://learn.microsoft.com/en-us/windows/win32/services/interactive-services,
https://learn.microsoft.com/en-us/windows-hardware/drivers/partnerapps/wi-fi-direct.
