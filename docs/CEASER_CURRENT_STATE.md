# CEASER NIX Current State

Last inspected: 2026-12-24

## Developer 1 checkpoint and working tree

- Worktree: `C:\Users\aksha\OneDrive\Desktop\New folder\CEASER-NIX-app`
- Branch: `feature/windows-app`
- Last local commit: `fdde5a108fa140b79ee2cd005e5fcdddbbc704b3` (`feat(windows-app): establish functional desktop application baseline`). The authorized push completed and `origin/feature/windows-app` matched this hash.
- Current uncommitted tracked changes: `clients/Cargo.lock`, `clients/windows/Cargo.toml`, `clients/windows/src/bin/desktop.rs`, `clients/windows/README.md`, `docs/CEASER_CURRENT_STATE.md`, `docs/DEVELOPMENT_PROGRESS.md`, and `docs/WINDOWS_FEATURE_PARITY.md`.
- No commit or push has been made for the changes above. `.scratch` and build outputs are excluded/ignored. Preserve all work; no reset, stash or cleanup.
- Verified remote `origin/feature/windows-services` now points to Developer 2 merge commit `a24ea43fa1842e1428185ce23630e47d0069606d`. Its parents are M01 security fix `0a643eb3fa867dae3e40f1200f44a34fe0e948ff` and native service foundations `5f2b8d6690aa4357ef3bbe696db5db00e8d08228`. The local sibling services worktree remains clean at the older checkpoint; I reviewed the pushed commit from an isolated `.scratch` archive and did not switch or edit that worktree.
- Other last observed refs: `origin/develop` at `9a84c5044b5b42a9c875ec7d0a833b71b2645c78`, `origin/feature/windows-port` at shared checkpoint `091e01e4edd4df5f39674d13b36103fee63297ba`. `main` source was not inspected.

## Implemented in the current uncommitted app work

- Native Win32 window, local Python brain supervision, readiness gating, existing Rust client task execution, visible per-task disclosure, dry-run only, output/status, Stop, restart and app-owned child cleanup.
- Compact topmost mode reuses the same task and connection state. It is DPI-aware, positions relative to the current monitor, restores the regular window and handles display changes. It does not claim capture exclusion.
- Ctrl+Alt+Space registration uses `RegisterHotKey`; conflicts are reported. Close-to-hide and tray popup include status, open/hide, settings, stop, restart and quit. The tray still uses generic `IDI_APPLICATION` art.
- App history uses `%LOCALAPPDATA%\CEASER NIX\history.json` and the macOS-compatible `TaskRecord` JSON shape. Up to 200 records are retained; the view lists up to 20, including bounded task output notes. Read/write/parse errors are surfaced as read-only history. Existing file replacement uses `MoveFileExW` replace-existing/write-through semantics.
- Provider:model settings validate against the provider identifiers in this brain build, constrain model characters, preserve other config lines, validate the candidate TOML using the existing Python runtime and replace the existing file only after validation. Credentials are not entered or written by the UI. An app-owned brain is restarted after save; environment overrides are reported and external brains are not killed.
- When no provider config or `CEASER_NIX_PROVIDER` environment setting exists, first launch shows a welcome prompt covering local brain/provider routing, per-task screen sharing, dry-run-only behavior, and unavailable voice/Drive. The affirmative path opens provider settings. This prompt repeats until config/provider environment exists; there is no separate onboarding-complete setting.
- The main window includes a privacy contract view and voice-state demonstration. The voice demo cycles Connecting, Listening, Transcript, Speaking, Stopped, and Failed using synthetic text only; it opens no microphone and starts no playback. Cancel returns to Stopped. The privacy view documents task media/scope/recipient/mode and Stop behavior, and explicitly reports that persistent service-enforced consent is not integrated.
- No brain task database is opened or manipulated. No source migration, service duplication, cloud integration, or change to the macOS app was made.

## Verification evidence

- Native MSVC build after these edits passed:
  `cargo build --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin ceaser-nix-windows-desktop`
- The final post-voice/privacy change reran the desktop test target: 4 passed, 0 failed. Windows client/core tests (47/51) passed earlier in this same worktree; those crates were not changed afterward.
- App binary unit tests passed 8/8 (history JSON shape, replace-existing writes, previous-task/result reload, corrupt-file preservation and rendering, empty/error rendering, provider validation/injection rejection, and top-level provider parsing).
- Windows client library tests passed 47/47. Shared core tests passed 51/51 (including 21 session fake, 6 brain E2E, and 3 protocol spec tests).
- Earlier authorized scratch GUI fake-provider run displayed task completion and dry-run output with synthetic fixture data only; no real screen/microphone capture or global input. Normal Quit ended the app-owned brain and closed its local port/control file.
- Earlier targeted UI-message verification observed regular size 520x620, compact size 396x270, topmost style, restore, close-to-hide, hotkey handler show, and native popup creation. No physical global shortcut was sent and no individual tray command was selected. No screenshot artifact was retained.
- A later local `fake:demo` GUI check drove all six synthetic voice states through targeted window messages and opened the Privacy dialog; the dialog text was not extracted by that probe. The app exited with code 0; a follow-up process/port check found no app, Python brain or listener left behind. This did not run a task, capture a screen or post input.
- A GUI settings check used an isolated scratch profile and `fake:demo`: the provider editor saved the TOML value and safely replaced its existing file. A History dialog opened with a seeded compatible record, but the probe did not extract its rendered body; pure UI-format tests now cover previous task/result, empty and corrupt states. No task or provider call occurred. Brain restart after save and full GUI body rendering remain unverified.
- `rustfmt --edition 2024 --check clients/windows/src/bin/desktop.rs` and `git diff --check` passed after the latest code and documentation edits.

## Developer 2 services commit review

- Independently archived latest commit `a24ea43` under ignored `.scratch`. Its Windows client library tests passed 61/61, shared core library tests passed 21/21, the Windows client binary built, and the two focused Python consent/Live tests passed after setting `PYTHONPATH` to the archived commit's `src` tree.
- The complete shared-core test command is **not green**: `session_fake` has 15 passed and 6 failed. The failures are `escape_twice_releases_what_the_agent_held`, `a_stop_mid_drag_lets_go_where_the_button_went_down`, `stop_cuts_a_wait_short_and_drops_what_follows`, `a_failed_post_releases_and_so_do_release_all_and_exit`, `takeover_fires_while_a_batch_runs_and_the_rest_never_runs`, and `the_runner_loop_sees_takeover_while_the_agent_holds_a_key`. The new unconditional production Drive denial rejects those fake Drive commands before the tests can exercise release/takeover behavior. Preserve release denial while providing a test-only route for the existing fake safety tests, or revise the tests to cover equivalent safety behavior without Drive.
- M01 closes the previous mock-grant issue: consent fixtures are `cfg(test)`, and production `InMemoryPrivacyService` returns `Unavailable` absent a grant. It also disables Drive in the shared core/Python/Swift paths and blocks real Live providers without a future server-issued grant. That is fail-closed, but it disables previously available macOS Drive UI/CLI behavior; product approval or a verified scoped grant implementation is needed before integration.
- Service scope remains partial: fakeable audio/voice, consent/privacy, credential and interrupt APIs are added. Native audio explicitly returns `PlatformUnavailable`; DPAPI source compiles but its runtime was not tested. No service is wired into the app.
- Developer 2 reports an interactive Windows Graphics Capture E2E pass with a 1920×1080 JPEG. We did not rerun that display-sharing test. No real microphone, playback, DPAPI store or global hook was used in this review.
- The isolated Windows binary build emits a non-fatal dead-code warning for `InMemoryPrivacyService::next_id` in non-test builds.

## Incomplete or not verified

- Onboarding is limited to the first-launch welcome/provider setup prompt; it has no saved completion state, permission steps or accessibility service setup. Settings still lacks broader app/overlay/shortcut preferences.
- The voice UI only simulates state changes. Developer 2 owns microphone capture/playback; no audio is captured or played.
- Current protocol supports session-scoped `memory.set`, not reading memory. macOS memory is separately stored at `~/.ceaser-nix/memory.json`; no compatible Windows persistent-memory reader exists. A read-only shared interface needs an approved proposal before implementation. Do not read or alter the brain DB.
- Current app consent is still a per-task warning/confirmation; Developer 2's new service is not wired to it. Drive is fail-closed in the latest services branch, with the core fake-safety test regression described above.
- Tray creation/menu opening has limited targeted evidence, but icon appearance, individual menu-item selection, duplicate prevention, Explorer restart behavior and tray cleanup were not fully verified. Icon is not branded.
- Settings save to an isolated profile is verified; successful brain restart after save, persisted history across a second GUI app start, startup/restart fault injection, physical hotkey, full DPI/multi-monitor interaction, app response under real use and resource measurements are not verified. History read/write, replace, corrupt JSON and displayed text are covered by unit tests.
- Native capture at the current app revision has not been exercised. Developer 2's `5f2b8d6` report and isolated library build show their interactive Windows 10 full-screen capture E2E passed; the separate restricted-sandbox `0x80070424` cause is still not proven. No capture module was modified in this app worktree.
- MSI, live provider requests, macOS/Linux runtime, production behavior and all global-input tests remain unverified. No API call was made.

## MSI and environment requirements

- `clients/windows/packaging/build-msi.ps1` requires `-PythonUrl` plus a 64-hex `-PythonSha256`. Expected archive: trusted CPython `python-build-standalone` `install_only`, `x86_64-pc-windows-msvc`, `.tar.gz`, containing `python\python.exe`.
- Script verifies SHA-256 before extraction, installs this project with pinned dependencies and wheels only, then uses WiX 5.0.2. CI variables: `CEASER_NIX_PY_URL`, `CEASER_NIX_PY_SHA256`.
- No archive URL or checksum is supplied in this worktree. No archive was downloaded and no MSI was built.

## Next steps

1. Keep work on `feature/windows-app`; preserve the Developer 2 worktree and source ownership boundaries.
2. Extend first-run onboarding and native settings where supported without adding new configuration semantics.
3. Integrate the graphical voice-state demo only with a fail-closed service contract; no microphone path until Developer 2 publishes it.
4. Coordinate a minimal memory read contract before exposing memory. Keep current task history local and app-owned.
5. Review the latest services merge `a24ea43`: its production grant path fails closed, but the complete shared-core test suite has six `session_fake` failures because fake Drive commands are denied. Reconcile the test path and approved shared contract, and decide whether disabling existing macOS Drive/real Live behavior is acceptable before app integration; use the approved branch/PR integration process rather than merging automatically.
6. Verify history body rendering/persistence and brain restart after the isolated settings save; the current targeted UI probe opened History but could not read its message body. Ask before global desktop input or paid provider calls.
7. Run format/diff checks, document evidence, then request checkpoint approval; do not commit or push without new authorization.
