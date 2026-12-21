# CEASER NIX Current State

Last inspected: 2026-12-21

## Git state

The shared checkout is on `feature/windows-port` at Phase 2 commit
`08f3750661774a0c1ce282e3e5105fa86adb6cba`, matching
`origin/feature/windows-port`. `develop` and `main` remain at their separately
observed refs (`9a84c50` and `cfe9842`); neither was changed. The tree is not
clean despite the earlier preparation text describing a clean tree. Six
tracked files are modified: `clients/core/src/runner.rs`,
`clients/windows/Cargo.toml`, `clients/windows/README.md`,
`clients/windows/packaging/CeaserNix.wxs`,
`clients/windows/packaging/build-msi.ps1`, and this file. Seven files are
untracked: root `AGENTS.md`, `clients/windows/src/bin/desktop.rs`, and five
new coordination/parity documents under `docs/`. All are accounted for in
this preparation. No Developer 2 implementation or unrelated untracked file
is present. No file was reset or discarded. Cargo build output and Python
scratch environments are ignored/generated and must stay out of commits.

## Parallel-development preparation

- Developer 1 owns the Windows Win32 app, state, onboarding/settings/task UI,
  process lifecycle, integration, installer and central progress docs.
- Developer 2 is assigned Windows audio, protected credentials, privacy and
  consent enforcement, emergency stop, physical-user interruption and native
  service validation. No Developer 2 branch or implementation is present yet.
- `AGENTS.md` defines repo-scoped coding-agent rules;
  `docs/DEVELOPER_OWNERSHIP.md` defines file boundaries;
  `docs/WINDOWS_INTERFACE_CONTRACTS.md` records proposed, not yet frozen,
  interfaces; `docs/PARALLEL_DEVELOPMENT_PLAN.md` records sequencing and
  branch procedure; `docs/DEVELOPMENT_PROGRESS.md` is owned by Developer 1.
- Selected framework: native Win32 through the existing Rust `windows` crate.
  No implementation branch has been created and no shared checkpoint was
  committed/pushed. Wait for founder review and approval.

## Phase 3 implementation and verification facts

- The prior uncommitted desktop shell adds a native command window, a
  per-task screen-sharing prompt, dry-run client subprocess, output/status and
  Stop controls, Settings file opener, History placeholder, tray menu, and
  Python brain launch/readiness handling. This is a basic shell, not the
  macOS floating overlay or complete app.
- Earlier recorded evidence: the shell launched with a scratch `LOCALAPPDATA`,
  reached the local fake brain, and an approved `fake:demo` dry-run task
  displayed `Task completed.`; no global mouse/keyboard input or paid/live
  provider request was used. The output edit value was not independently read
  back. Startup/normal-quit cleanup was previously observed in that scratch
  environment.
- The current uncommitted source adds a Windows Job Object for child cleanup.
  Its first build attempt found the missing `Win32_Security` crate feature; the
  feature is now enabled. Latest `cargo check --locked --manifest-path
  clients/Cargo.toml -p ceaser-nix-windows --all-targets --target
  x86_64-pc-windows-msvc` passed, and `cargo build --locked --manifest-path
  clients/Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin
  ceaser-nix-windows-desktop` built both executables. The latest Job Object
  changes compile. Child cleanup after that patch and UI runtime paths have
  not been re-tested.
- `cargo test --locked --manifest-path clients/Cargo.toml -p
  ceaser-nix-client-core` passed 51 tests (21 unit, 6 brain E2E, 21 fake
  session, 3 protocol). `cargo test --locked --manifest-path
  clients/Cargo.toml -p ceaser-nix-windows --lib --target
  x86_64-pc-windows-msvc` passed 47 Windows client unit tests. These unit tests
  did not send global desktop input. The opt-in `clients/windows/tests/e2e_windows.rs`
  integration suite was not run because it injects input/captures a real
  desktop. No full Python/workspace regression suite was run for Phase 3.
- Rust 1.88.0 stable MSVC target, VS 2022 Build Tools 17.14.47, and SDK
  10.0.26100.0 were previously detected. `rustfmt` was added to the user
  toolchain. Workspace-wide `cargo fmt --all -- --check` reports formatting
  differences in two pre-existing, unmodified files (`clients/brain/gate/tests/parity.rs`
  and `clients/core/tests/brain_e2e.rs`); these unrelated files were not
  changed. `rustfmt --edition 2024 --check clients/core/src/runner.rs
  clients/windows/src/bin/desktop.rs` passed for the changed Rust files.
- A clean non-editable Python environment `.scratch/phase3-python-clean-20261221`
  previously installed the project/dependencies; `pip check`, CLI version,
  and package/MCP/MSS imports passed. The pre-existing `.venv` remains
  preserved. Scratch/build directories are not to be staged.
- Earlier desktop RSS was measured around 32.3 MiB; idle CPU was 0 ms/s at
  the precision of a 2-second sample. Brain RSS, capture frequency/latency,
  dry-run resource use and authoritative startup latency were not measured.
- Default `LOCALAPPDATA` access failed within the restricted execution
  environment; a scratch location worked. Normal user-profile behavior outside
  the sandbox is not proven. MSI was not built/installed. Tray menu, crash
  cleanup after the latest patch, live providers and macOS/Linux runtime were
  not verified.

## Product and safety boundary

The existing Python brain, Rust Windows engine/protocol and macOS app remain
the product foundation. Existing Rust transport accepts local loopback only;
shared session defaults are dry-run and non-UI confirmation policy denies.
The current desktop UI only invokes dry-run. It does not establish a native
Windows credential store, microphone service, complete consent enforcement,
history UI, overlay or verified service-level emergency-stop experience.
Drive mode remains unavailable from this shell.

## Next actions

1. Review the proposed shared documents and the safe preservation/separation
   procedure; all are uncommitted. Do not commit or create branches before
   explicit approval.
2. On approval, checkpoint only the shared documents on `feature/windows-port`;
   exclude the desktop implementation, runner/manifest/installer changes and
   other unfinished Developer 1 code.
3. Preserve Developer 1 tracked changes as a binary diff and the untracked
   desktop source as a file copy, create both worktrees from the same shared
   checkpoint, and reapply only Developer 1 work to `feature/windows-app`.
4. Keep `feature/windows-services` at the identical checkpoint and hand off
   Developer 2 ownership. Never reset or discard the original dirty checkout.

No commit, push, branch creation or merge was performed in this preparation.
