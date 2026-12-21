# CEASER NIX Windows feature parity

This focused matrix compares visible macOS features to Windows code and service readiness. It does not treat shared Python capabilities or compiling a native binary as proof of UI parity.

## Framework decision

**Selected: native Win32 APIs through the repository's existing pinned Rust `windows` crate.** It directly fits the Rust Windows engine, native capture/UIA, process management, tray and MSI packaging while avoiding a second frontend runtime. The cost is manual layout, accessibility, overlay, DPI and event-loop work. Tauri adds web build/WebView packaging; a Rust renderer adds a separate GUI dependency; WPF/WinUI adds a .NET boundary/runtime. Revisit only if the measured development or accessibility cost justifies that footprint.

## Parity matrix

| macOS capability | Existing macOS source | Windows starting point | Needed work / verification | Status |
| --- | --- | --- | --- | --- |
| Menu bar / tray | `app/Sources/CeaserNixApp/main.swift` | Uncommitted Win32 `Shell_NotifyIconW` icon and Open/Hide/Quit popup in `clients/windows/src/bin/desktop.rs` | Replace generic icon, verify actual click/menu/quit behavior, accessibility and app restart. | PARTIAL |
| Companion popover / floating overlay | `app/Sources/CeaserNixApp/PopoverView.swift`, `AppState.swift` | Basic resizable Win32 top-level window | Design overlay, topmost/focus behavior, display placement, DPI and own-window capture policy; verify on Windows. | NOT IMPLEMENTED |
| Task/session UI and status | `PopoverView.swift`, `AppState.swift`, `CeaserNixClient/BrainConnection.swift` | Native text request, per-task screen-sharing dialog, output/status, stop; existing Rust CLI/session protocol | Verify ongoing output/error/stop/reconnect and session lifecycle. Current task calls existing client with `--mode dry-run`. | PARTIAL |
| Onboarding and permissions | `OnboardingView.swift`, `OnboardingAgentStep.swift`, `OnboardingVoiceStep.swift` | No first-run flow; current window asks before its task capture | Implement explicit persistent disclosure, provider/model, microphone and accessibility onboarding; gate services below UI. | NOT IMPLEMENTED |
| Settings/provider/model | `SettingsView.swift`, `CeaserNixCore/BrainLaunch.swift` | Settings button opens existing `~/.config/ceaser-nix/config.toml` in Notepad | Build native panes and safe validation; use protected credential service before offering key entry. | PARTIAL |
| Screen capture/privacy | `CeaserNixCore/Disclosure.swift`, `AppState.swift`; Windows `clients/windows/src/win/capture.rs`, `winlist.rs` | Native capture is in engine; shell prompt warns and dry-run task has passed a local fake-provider check | Enforce grants at every capture/send boundary; implement/examine own-window exclusion, recipient changes and stale-grant invalidation. | PARTIAL |
| Voice capture/playback | `CeaserNixClient/Audio.swift`, `Speech.swift`, `SpeechModel.swift`; brain `src/ceaser_nix/audio/**` | Existing Python voice and protocol event foundations; no Windows audio service/UI | Define/implement native audio adapter, service lifecycle, consent and playback cancellation; validate devices with opt-in tests. | NOT IMPLEMENTED |
| Credential storage | macOS `KeychainStore` referenced by `AppState.swift`/`BrainLaunch.swift` | No Windows protected credential service verified | Implement Windows-protected store and short-lived child handoff; test permissions/error paths, never write secrets to config/log/argv. | NOT IMPLEMENTED |
| History and memory UI | `HistoryView.swift`, `CeaserNixCore/Memory.swift`, `AppState.swift` | History button explains UI is not implemented; brain behavior remains separate | Expose existing supported state without changing storage semantics. | NOT IMPLEMENTED |
| Emergency stop / physical interruption | `CeaserNixCore/Safety.swift`, `CeaserNixClient/InputTap.swift` | Existing shared `clients/core/src/safety.rs` and `clients/windows/src/win/monitor.rs`; shell Stop button | Service ownership, current UI action path, cancellation races and fail-safe monitor-loss tests. No global action validation here. | PARTIAL |
| Consent enforcement | `CeaserNixCore/Disclosure.swift`, `AppState.swift` | Shell task dialog is a visible prompt only | Build service-enforced grants for media/scope/recipient/mode, fail closed and test; UI prompt is not proof of enforcement. | NOT IMPLEMENTED |
| Brain/app lifecycle | `CeaserNixCore/BrainLaunch.swift`, `AppState.swift`; Windows Python CLI + Rust client | Existing shell locates Python, starts loopback brain, polls readiness and gracefully stops owned brain; recent job-object cleanup edit unverified | Finish and test process assignment/startup races, error recovery, app quit and crash cleanup. | PARTIAL |
| Installer/start menu | macOS app packaging; Windows `clients/windows/packaging/` | Uncommitted MSI staging and Start Menu shortcut changes | Build and install MSI; verify uninstall, shortcut target, owned brain packaging and upgrade behavior. | PARTIAL |
| Shared protocol semantics | `app/Sources/CeaserNixCore/Protocol.swift`, `clients/protocol/**`, `protocol/**` | Existing protocol v1/session types; no Windows Live capability advertised | Reuse v1 meanings; any extension requires coordinated schema and both-side conformance tests. | IMPLEMENTED (shared baseline) |

## Verification boundary

The earlier Phase 3 work reported a successful fake-provider dry-run in the GUI and a debug build before the newest process job-object changes. A subsequent build attempt found that `CreateJobObjectW` requires the `Win32_Security` Cargo feature; that feature was added, but the retry was interrupted before a result. Therefore the present desktop source is not currently build-verified. MSI, tray interaction, service contracts, Windows audio/credential storage and production release behavior are not verified. Full Python/workspace suites, macOS and Linux runtimes have not been rerun for Phase 3.
