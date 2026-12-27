# CEASER NIX Current State

Last inspected: 2026-12-27

## Developer 1 worktree

- Repository: `C:\Users\aksha\OneDrive\Desktop\New folder\CEASER-NIX-app`
- Branch: `feature/windows-app`
- Developer 1 application checkpoint: `21a11d2e1bdfa66ed43ef7350b30ebb254332c26` (`feat(windows-app): complete independent desktop workflow and local memory view`).
- This independent application checkpoint covers `clients/windows/src/bin/desktop.rs` and its verification records on `feature/windows-app`.
- No files in Developer 2's worktree or service implementation were changed. No merge was performed.
- The latest observed remote `feature/windows-services` is `15d10105610ae35852daab80ef5f6f8c3c4e797a`; it was fetched for read-only review. Its changes are not integrated into this app branch.

## Developer 1 implementation in this worktree

- Native Win32 shell supervises the local Python brain, waits for readiness, runs the existing Rust client in dry-run mode, shows task state/output, requests per-task screen-sharing confirmation, and offers stop/restart/quit controls. The app-owned child process is assigned to a kill-on-close Job Object.
- A hotkey registration conflict now updates the app status line instead of opening a modal dialog; manual window and tray controls remain available. A named per-session mutex prevents duplicate instances, and a second launch activates the existing window. Focused tests cover the conflict status and mutex single-owner behavior.
- Compact topmost mode, DPI-aware placement, tray menu, close-to-hide, and Ctrl+Alt+Space registration are implemented. A previous scratch build opened a conflict dialog when the shortcut was owned, blocking its own controls; the source now reports the conflict non-modally. Unit coverage passes; live conflict interaction remains unverified.
- App task history persists locally at `%LOCALAPPDATA%\CEASER NIX\history.json`, retaining at most 200 records and showing up to 20 with bounded output notes. The brain task store used here is in-memory, so this app-owned file provides durable history across app restarts rather than duplicating a persistent brain history database.
- The read-only Memory view reads the existing version 1 JSON at `%USERPROFILE%\.ceaser-nix\memory.json`; it falls back to `%USERPROFILE%\.freefall\memory.json` only when the CEASER NIX directory does not exist. It displays stored preferences/tasks locally and never sends or edits them. Missing, empty, unreadable, malformed and unsupported-version states are represented. No per-user memory file exists on this test host, so its Windows ACL could not be inspected; equivalence to macOS's explicit 0700/0600 permissions remains unverified. Protocol v1 has session-scoped `memory.set`, not a memory-read endpoint.
- Declining the first-launch welcome prompt writes `%LOCALAPPDATA%\CEASER NIX\onboarding-complete`. This records dismissal only; it is not provider setup or permission consent.
- Provider/model settings validate provider identifiers and model text, preserve unrelated config lines, validate candidate TOML with the existing Python runtime, and replace the existing file only after validation. Credentials remain environment-only. Provider config update behavior has a unit test.
- The voice panel remains a synthetic state demonstration; it does not open a microphone or play audio. Per-task screen confirmation is not a persistent service-enforced grant. Drive mode remains unavailable.
- The task worker now reports explicit `done`, `failed`, or `stopped` outcomes after output readers drain, so completion/failure/cancellation are distinguished and final output is not omitted from history.
- No shared protocol, service, macOS, cloud, or Developer 2 files were changed.

## Verification performed

All commands below ran in the D1 repository on 2026-12-24. Cargo used an isolated ignored target directory because the existing user app process had the normal desktop executable open.

| Check | Result |
| --- | --- |
| `cargo test --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows-desktop` | 18 passed, 0 failed |
| `cargo build --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin ceaser-nix-windows-desktop` | Passed |
| `cargo test --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --lib` | 47 passed, 0 failed |
| `cargo test --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-client-core` | 51 passed, 0 failed; 0 doc tests |
| `rustfmt --edition 2024 --check clients\windows\src\bin\desktop.rs` | Passed |
| `git diff --check` | Passed |
| `cargo fmt --manifest-path clients\Cargo.toml --all -- --check` | Reports pre-existing formatting differences in `clients/brain/gate/tests/parity.rs` and `clients/core/tests/brain_e2e.rs`; neither file was changed. |

The desktop unit tests cover local history rendering/persistence/corrupt-file preservation, memory parsing and path errors, task outcome mapping, provider configuration preservation, and onboarding marker writing. Rust unit tests are not evidence of successful interactive rendering or live Windows capture.

Earlier in the same D1 effort, focused Python tests passed 40/40. They were not rerun because this completion pass changed only Rust and documentation. No paid provider request or credential was used.

## Interactive checks and limits

- The user confirmed the old desktop process PID 656 was ended. A later process check found no PID 656; the test app instances below were launched from the isolated scratch build and exited through the app's own Quit command.
- A fake-provider dry-run was completed using an isolated profile and the debug-only synthetic client. The app waited for the local Python brain, enabled Run, showed the synthetic-test consent text, negotiated the existing protocol/session, received five successful command acknowledgements, displayed the session/task/`say:` lines in its output edit, recorded a `done` task and showed `Task completed.`. The edit text was read with a targeted `WM_GETTEXT` message; external `GetWindowText` does not return another process's edit contents. The synthetic client captured no real display or microphone and posted no mouse or keyboard input. This does not verify the native screen-capture path or a live provider.
- A separate Codex-run normal-client attempt used `fake:demo` and the local Python brain. After the screen-sharing dialog was accepted, native capture failed in `GraphicsCaptureSession::IsSupported()` with `0x80070424` (`The specified service does not exist as an installed service`). The runner failed closed before creating a capture item or sending a frame. The app calls `CoInitializeEx(COINIT_MULTITHREADED)` before constructing backends; there is no evidence here that the application omitted COM initialization.
- Host details during that failure: registry reports Windows 10 Home Single Language, display version 26H2, build 26300.10253. The current shell and active console both reported session 2, with Explorer in session 2. The display-adapter query was denied by Windows, so driver presence/version could not be verified. This reproduces the prior `0x80070424` failure on an interactive console but does not identify whether the cause is this host's graphics/service configuration or an application defect. No capture fallback was tried.
- Founder-provided native capture E2E: in an interactive PowerShell session, the supplied command ran `full_screen_capture_sends_the_primary_display`; it passed 1/1 with 3 filtered, captured a 1920×1080 frame, and completed in 0.72 s. This establishes capture success on that founder-operated host and was not executed by Codex. Codex's separate `0x80070424` remains observed, but its cause is unproven; no service, driver, sandbox or app defect is established. No capture engine change or fallback was made. The E2E does not verify a GUI task through capture to provider completion.
- The fake GUI checks displayed an empty history view, loaded fixture preferences/tasks in the read-only Memory view, displayed the completed task in History, and showed that task again after app relaunch. Two sequential fake tasks also completed in one app instance, each with visible output and a `done` history record. A delayed synthetic task was stopped through the app and recorded `stopped`; no global input was involved. Separate scratch-profile checks verified legacy `.freefall` memory fallback, CEASER path precedence, missing/corrupt/unsupported-version messages, and unchanged fixture bytes. The empty version-1 memory state is covered by the desktop unit test. A second launch exited while the first instance stayed running, confirming the duplicate-instance guard on this host. Normal Quit exited the app and its owned brain; no test app or isolated-venv brain process remained afterward.
- A fresh profile showed first-launch onboarding; choosing No wrote the dismissal marker, and relaunch did not show the prompt again. Saving `fake:demo` in Settings wrote the expected config and replaced the owned brain PID; the restarted brain returned to ready. With an intentionally invalid Python path and a PATH containing only Windows System32, the app displayed `Brain startup failed: program not found`, kept Run disabled, and Quit exited cleanly. Terminating only the test-owned brain child produced `Local brain stopped`, disabled Run, and allowed Restart brain to start a new ready child; Quit then left no children.
- The six voice demo states (Connecting, Listening, Transcript, Speaking, Stopped, Failed) were displayed as synthetic states with no audio I/O. The Privacy view displayed primary-display scope, local brain/configured-provider destination, dry-run, per-task consent, Stop, no persistent grant and unavailable Drive mode.
- The native Edit control did not expose a UI Automation ValuePattern from the direct-handle probe on this host. The authorized task text was set through a message to the app's own Edit control; no global input was sent. Screen-reader behavior, real desktop keyboard/mouse input, shortcut-conflict interaction with another app, and individual tray selections remain unverified. The shortcut conflict's non-modal behavior is unit-tested.
- Earlier targeted UI-message checks verified normal/compact dimensions, topmost toggling, restore, close-to-hide and hotkey-message show behavior. Real audio I/O, microphone, paid/live provider requests, screen-capture latency/frequency, MSI installation and release behavior remain unverified.
- No global keyboard/mouse input, microphone, live provider request, or paid API call was made.
- Native capture E2E passed on the founder-operated interactive host, while Codex's separate normal-client attempt still fails at support detection with the HRESULT above. Full GUI-to-native-capture task execution, screen-capture latency/frequency, MSI installation and release behavior were not measured or verified.
- Synthetic-client resource sample (Windows 10 Home Single Language, build 26300.10253; Intel Core i5-11400H, 12 logical processors; interactive session 2): `GetProcessTimes` and `GetProcessMemoryInfo` sampled the app and its direct Python brain child. In one run, the window appeared in 0.02 s and the brain-ready status appeared in 1.04 s. A separate five-second idle sample reported 30.4 MiB app working set, 4.1 MiB brain working set, 34.5 MiB combined, and 0.0% CPU for each at the tool's displayed precision. Synthetic task completion was 0.326–0.328 s across two runs; observed combined working set during the task was 34.9–35.1 MiB. These are single-host fake-provider/debug-client measurements, not native-capture or live-provider performance. One instrumented run did not read a ready status until its 20-second wait limit despite recording a completed fake task, so brain-ready timing needs a repeatable status probe before being treated as stable.

### Founder-run native capture E2E

The founder provided the result from an interactive PowerShell session (not run by Codex):

```powershell
$env:CEASER_NIX_WINDOWS_E2E = '1'
rustup run 1.98.1 cargo test --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --test e2e_windows --target x86_64-pc-windows-msvc full_screen_capture_sends_the_primary_display -- --exact --nocapture
```

Result: 1 passed, 0 failed, 0 ignored, 3 filtered; captured frame 1920×1080; test duration 0.72 s. This verifies the native capture E2E on that interactive host. Codex's separate normal-client attempt failed at `GraphicsCaptureSession::IsSupported()` with `0x80070424`; its cause remains unproven. No capture source was changed. A complete GUI-to-capture task and a real-provider task remain unverified.

## Developer 2 services branch review

The latest observed remote `feature/windows-services` head is `15d10105610ae35852daab80ef5f6f8c3c4e797a`, following `665dbe2` and `a24ea43`. Developer 2's progress record says `665dbe2` restored the existing consent-gated Drive and Live behavior and that all six previously failing `session_fake` tests now pass. The latest report lists 62 Windows service library tests and a passing shared-core suite (21 unit, 6 brain E2E, 21 session_fake, 3 protocol). These are D2-reported results; Codex did not execute that branch's tests. Its worktree and files were not changed.

D2 service APIs remain unintegrated. The latest D2 report says native WASAPI capture/playback is not available and its adapter remains fail closed; DPAPI runtime behavior and real physical-interruption hooks were not verified. D2 reports default-deny consent/privacy unit coverage, but application capture/transmission boundary wiring and a server-issued scoped grant lifecycle remain outstanding. The founder-provided interactive full-screen capture E2E passed as recorded above. The separate Codex-context error `0x80070424` is not conclusively attributed to the application or environment.

### Application integration boundary reviewed at `15d1010` (service interfaces unchanged since `a24ea43`)

The reviewed D2 contracts are local Rust service APIs, not a new wire protocol. Application wiring should be a small app-owned service coordinator, with all services owned by the app/session state and stopped/revoked during task cancellation and shutdown:

- Audio: `AudioCapture::start(&mut self, Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError>`; stream `next_chunk`/`stop`; `AudioPlayback::play(PlaybackChunk)`/`stop`. Current `NativeAudio` returns `PlatformUnavailable`, so the synthetic voice UI must stay synthetic.
- Voice events: `VoiceEvent::{Connecting, Listening, Transcript { text, final_segment }, Speaking, Stopped, Failed(VoiceError)}`. UI can map these only after a real authorized voice session exists; the current button does not create one.
- Credentials: `CredentialStore::{read, write, delete, contains}` over account names and redacted `Secret`. No credential UI or plaintext fallback should be added; defer use until DPAPI runtime and child handoff are verified.
- Privacy: `authorize_capture(scope, destination) -> Result<PrivacyGrant, PrivacyError>`, `is_authorized(grant, now_ms)`, and `revoke(&grant)`. The production in-memory implementation has no server-backed grant source and fails closed; do not treat its test-only grants as production consent.
- Consent: `request(Disclosure) -> Result<ConsentDecision, ConsentError>`, `covers(&Disclosure)`, and `revoke()`. Production `DenyingConsentService` denies requests. It cannot replace the current per-task UI until an approved grant issuer and persistence/lifecycle are defined.
- Interruption: `InterruptService::observe(UserEvent, agent_busy) -> InterruptEvent`, `stop(StopReason)`, and `monitor_lost()`. Existing runner safety remains authoritative; app shutdown must request task cancellation and release held input before stopping any added worker.

Smallest expected app touchpoints are `clients/windows/src/bin/desktop.rs` task start/stop, per-task disclosure, task result handling, and `cleanup()`. No shared core/protocol changes are needed merely to host these local traits; protocol changes become necessary only if voice or grant state must cross the brain boundary. Before integration, review the restored consent-gated Drive/Live behavior against the approved safety contract and establish the server-issued scoped grant lifecycle. The previous six fake Drive safety-test failures are reported resolved in `15d1010`; this app worktree did not rerun them. No adapter source was added because native audio, production grants and runtime service verification are still incomplete.

## Packaging and release boundary

`clients/windows/packaging/build-msi.ps1` requires `-PythonUrl` and a 64-hex `-PythonSha256`; it checks the archive hash before extraction, installs the project and pinned dependencies with wheels only, and invokes WiX 5.0.2. The packaging target is x64 Windows (`x86_64-pc-windows-msvc`) and CPython 3.11 or newer; the expected `install_only` `.tar.gz` contains `python\python.exe`. A previously verified official candidate is the `python-build-standalone` CPython 3.13.18 release asset at `https://github.com/astral-sh/python-build-standalone/releases/download/20261211/cpython-3.13.18+20261211-x86_64-pc-windows-msvc-install_only.tar.gz`, SHA-256 `b2beeb6595d743546592a04c476f80b0f840073c04f281993b07499f7c80fa9e`. CI inputs are `CEASER_NIX_PY_URL` and `CEASER_NIX_PY_SHA256`. The MSI stages the two Rust executables, bundled Python brain and dependencies, `ceaser-nix-brain.cmd`, and `LICENSE.txt`; WiX installs per-machine under Program Files, adds `bin` to system PATH, and creates a Start Menu shortcut. No runtime archive was downloaded, no new external tool was installed in this pass, and no MSI was built. Final install/upgrade/uninstall validation remains open.

## Next steps

1. The latest D2 head is now reviewed read-only. Before service integration, approve the restored consent-gated Drive/Live behavior and define the server-issued scoped grant lifecycle; then wire the existing service interfaces without weakening fail-closed boundaries.
2. Keep native audio, credentials, consent/privacy and interruption behind their existing interfaces. During task cancellation and app shutdown, cancel the task, release held input, revoke grants and stop service workers before tearing down the owned brain.
3. Verify actual tray icon appearance/selection, foreground activation, Ctrl+Alt+Space, shortcut cleanup and screen-reader behavior with approved interactive checks.
4. Verify a complete GUI-to-native-capture task, then live-provider behavior only with explicit credential and paid-call approval. MSI install/upgrade/uninstall remains separate release work.
