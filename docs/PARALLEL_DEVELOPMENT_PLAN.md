# CEASER NIX parallel Windows development plan

## Baseline and preparation boundary

The shared baseline is `feature/windows-port` at `08f3750661774a0c1ce282e3e5105fa86adb6cba` (Phase 2). `main` and `develop` are not work targets. On inspection, the shared checkout is still at that commit, but is not clean: an earlier, uncommitted Phase 3 desktop-shell effort exists. It must be reviewed and deliberately included or excluded before a shared-contract checkpoint is committed. This preparation does not commit, push, create branches, merge, or expand the GUI implementation.

## Framework decision

Use the existing Rust `windows` crate with direct Win32 APIs for the Windows shell. The codebase already has Rust Windows capture, UI Automation, process and safety integration. Win32 avoids an additional GUI runtime and lets the app own Python/Rust child processes directly. It supports top-level windows, overlays, tray icons, native shortcuts, DPI APIs and Windows installer packaging. The costs are manual layout/accessibility/state work and a need for focused UI tests. The existing uncommitted desktop shell is a basic Win32 window, so this is a decision and starting point, not a completed product UI.

Tauri would introduce a web frontend/build toolchain and WebView packaging. A Rust-rendered GUI would add a renderer dependency and still need explicit native overlay/tray work. A .NET shell would add a separate runtime and IPC boundary. Reconsider only if measured accessibility, UI iteration or maintenance needs outweigh those costs.

## Work sequence and dependencies

1. Agree and freeze the interface contracts in `WINDOWS_INTERFACE_CONTRACTS.md` on one shared checkpoint.
2. Developer 2 implements audio, secret storage, consent/privacy services and stop/input-interruption services on `feature/windows-services`, starting from that checkpoint. They publish branch-specific evidence and tests.
3. Developer 1 continues the Win32 shell on `feature/windows-app`, using contract mocks only where required. Safety and privacy mocks deny access and never post input.
4. Each branch runs its own focused tests and records exact commands, outcomes and commit IDs.
5. Review branch ownership and contracts; integrate only by explicit approval through a PR targeting `feature/windows-port`.
6. After integration, run Windows service tests, GUI tests with fake providers, Python/Rust regressions, packaging checks, and macOS/Linux compatibility checks where the required hosts are available.

Developer 1 can develop the window layout, task display, ordinary settings and process-state presentation independently. Audio/session controls and consent screens depend on the service contracts and must not simulate native authority. Developer 2 can develop isolated native services and tests against the contract without editing the shell. Both depend on coordinated definitions for voice events, consent state and lifecycle.

## Safe checkpoint and branch separation (after founder approval only)

The current checkout has tracked Developer 1 implementation changes and one
untracked GUI source file. Keep it intact as the preservation copy. Do not
switch this dirty checkout. First review and commit only the common foundation
files (`AGENTS.md` and the six coordination/parity/current-state documents) on
`feature/windows-port`; exclude all unfinished GUI, runner, Cargo manifest and
installer changes. Push that shared commit only after explicit authorization.

After the shared commit is the reviewed `HEAD`, save the remaining tracked
Developer 1 diff as a Git binary patch and copy the untracked desktop source to
an ignored backup path. Verify both files exist and inspect the patch before
using it:

```powershell
New-Item -ItemType Directory -Force .scratch\parallel-preserve | Out-Null
cmd.exe /d /c 'git diff --binary HEAD > .scratch\parallel-preserve\developer1.patch'
Copy-Item clients\windows\src\bin\desktop.rs .scratch\parallel-preserve\desktop.rs
Get-Item .scratch\parallel-preserve\developer1.patch, .scratch\parallel-preserve\desktop.rs
git diff --binary --stat HEAD
```

Create both worktrees from the exact shared commit, using sibling paths under
the parent workspace (do not switch or reset the original dirty checkout):

```powershell
$checkpoint = git rev-parse HEAD
$appTree = Join-Path (Split-Path (Get-Location) -Parent) 'CEASER-NIX-app'
$serviceTree = Join-Path (Split-Path (Get-Location) -Parent) 'CEASER-NIX-services'
git worktree add $appTree -b feature/windows-app $checkpoint
git worktree add $serviceTree -b feature/windows-services $checkpoint
```

Reapply the saved patch only in the Developer 1 worktree, and copy the one
untracked source file there. Verify the patch first; leave the original dirty
tree untouched as a recovery copy:

```powershell
git -C $appTree apply --check (Join-Path (Get-Location) '.scratch\parallel-preserve\developer1.patch')
git -C $appTree apply (Join-Path (Get-Location) '.scratch\parallel-preserve\developer1.patch')
New-Item -ItemType Directory -Force (Join-Path $appTree 'clients\windows\src\bin') | Out-Null
Copy-Item .scratch\parallel-preserve\desktop.rs (Join-Path $appTree 'clients\windows\src\bin\desktop.rs')
git -C $appTree status --short --branch
git -C $serviceTree status --short --branch
git -C $appTree rev-parse HEAD
git -C $serviceTree rev-parse HEAD
```

Both branch `HEAD`s must equal `$checkpoint` before Developer 1's patch is
applied. Developer 2 starts from the clean service worktree. Keep the patch,
desktop copy and original dirty worktree until both the app branch contents
and service branch baseline are verified. Do not remove backups or reconcile
the original worktree without separate approval. Do not use `git stash`, reset,
clean, force-push or automatic merge.

## Coordination

- `docs/DEVELOPER_OWNERSHIP.md` is the file-level ownership map.
- `docs/WINDOWS_INTERFACE_CONTRACTS.md` is the proposed shared API boundary.
- `docs/DEVELOPMENT_PROGRESS.md` is maintained by Developer 1 only; Developer 2 supplies a branch-local report to avoid competing edits.
- Shared manifests, lockfiles, protocol files and CI/build configuration are coordinated changes. Make a proposal first, record affected owners, then obtain agreement before editing.
- No automatic merge. Review changed paths, rename inventory, dependency changes, test evidence, privacy/safety behavior and unresolved conflicts before integration.

## Scope guardrails

Preserve Python brain, Rust native engine, shared protocol and the macOS application. Keep Drive mode unavailable until consent, interruption and emergency-stop behavior are implemented and verified. Do not make live provider calls, send global input, weaken guards, add cloud infrastructure, or claim mock/native parity without evidence.
