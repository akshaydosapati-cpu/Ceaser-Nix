# CEASER NIX Current State

Last inspected: 2026-12-21

## Git and parallel worktrees

- Active Developer 1 worktree: `C:\Users\aksha\OneDrive\Desktop\New folder\CEASER-NIX-app`, branch `feature/windows-app`, HEAD `091e01e4edd4df5f39674d13b36103fee63297ba`.
- The Developer 1 implementation below remains uncommitted. The original dirty checkout and its preservation backups remain intact. Do not develop in that preservation-only checkout.
- The sibling `feature/windows-services` worktree was previously verified clean at the same shared checkpoint. A read-only review of its remote branch found no Developer 2 implementation or branch-local progress report.
- `origin/develop` was observed at `9a84c50`; `origin/feature/windows-port`, `origin/feature/windows-app` and `origin/feature/windows-services` were at the shared checkpoint. `main` was not inspected for this continuation. No commit, push or merge has happened in this work.
- Current uncommitted Developer 1 files: `clients/core/src/runner.rs`, `clients/windows/Cargo.toml`, `clients/windows/README.md`, `clients/windows/packaging/CeaserNix.wxs`, `clients/windows/packaging/build-msi.ps1`, `clients/windows/src/bin/desktop.rs` (untracked), `docs/WINDOWS_FEATURE_PARITY.md`, `docs/DEVELOPMENT_PROGRESS.md`, and this document. `.scratch` contains ignored Python/build/runtime artifacts and is excluded from source changes.

## Windows app implementation and verified evidence

- The app is a native Win32 shell beside the existing Windows client. It starts a local Python brain, waits for readiness before enabling Run, presents a per-task disclosure, invokes the existing client in dry-run, displays output, and offers Stop, Settings, History, tray and Quit controls.
- App-owned lifecycle work now reports a lost local connection, offers a brain restart action, waits for task stdout/stderr readers before showing completion, and assigns app-owned children to a kill-on-close Job Object. History is an in-memory list scoped to the current app run; it does not change brain persistence or memory.
- A debug-only `CEASER_NIX_UI_TEST_FAKE_CLIENT=1` path invokes the existing CLI's `--fake` mode. Its consent disclosure states that it uses synthetic fixture data and sends no mouse or keyboard input. Release builds ignore this variable.
- Python 3.13.5 and Rust 1.88.0 MSVC are installed. The app worktree has an isolated Python environment at `.scratch/phase3-python` and a Cargo target directory at `.scratch/cargo-target`.
- Build passed: `cargo build --locked --manifest-path clients\Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin ceaser-nix-windows-desktop` (MSVC developer environment, Windows).
- Windows client library tests passed: `cargo test --locked --manifest-path clients\Cargo.toml -p ceaser-nix-windows --lib --target x86_64-pc-windows-msvc` — 47 passed, 0 failed.
- Core tests passed: `cargo test --locked --manifest-path clients\Cargo.toml -p ceaser-nix-client-core` — 51 passed, 0 failed.
- Scratch GUI verification launched the app and local fake brain with provider `fake:demo`, accepted only the fake-client disclosure via targeted UI Automation, and read task output ending in `Task completed.`. The output described a dry-run plan and explicitly said nothing was posted. No real screen or microphone was captured and no global input was sent.
- Normal app Quit ended the app and its owned brain. Port 8765 stopped listening and the isolated runtime control file was removed.
- `rustfmt --edition 2024 clients/windows/src/bin/desktop.rs clients/core/src/runner.rs` and `git diff --check` passed.

## Incomplete or blocked

- The Win32 screen-capture path was not exercised by fake-client mode. In the restricted desktop environment, Windows Graphics Capture previously failed during support detection with `0x80070424` (“The specified service does not exist as an installed service”). Cause has not been proven to be an app defect or an environment restriction. Do not claim native capture verified.
- Brain restart/error fault injection, tray menu interaction, MSI build/install/uninstall, a live provider, production behavior, and ordinary user-profile behavior outside the scratch sandbox remain unverified.
- The opt-in Windows E2E suite that sends global input was not run. No global mouse/keyboard test was performed.
- The shell does not yet provide the macOS floating overlay, first-run onboarding, native settings/provider panes, persistent history or memory inspection, voice UI, or global activation shortcuts. The History view added here is temporary and session-only.
- Developer 2 owns Windows audio, protected credential storage, service-enforced consent/privacy, emergency stop and physical-user interruption services. No implementation from that branch is present to integrate. Do not duplicate those services or imply that the UI disclosure is native consent enforcement.
- MSI release, live providers, macOS/Linux runtime and full Python/workspace regression suites have not been verified for this continuation.

## Next work

1. Continue on `feature/windows-app` only. Keep the original preservation checkout and Developer 2 worktree untouched.
2. Add focused app tests for brain startup failure/retry, lost connection, task cancellation and history display using local fake fixtures only.
3. Review Developer 2's branch-local report and implementation read-only when published; integrate services only through the approved branch/PR process.
4. Address overlay, onboarding, native settings and persistent history/memory presentation within Developer 1 ownership, while leaving credential/privacy/audio/physical interruption authority to Developer 2.
5. Build and inspect MSI separately before calling packaging verified. Do not commit or push this implementation until explicitly approved.
