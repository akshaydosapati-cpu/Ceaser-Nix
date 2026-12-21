# CEASER NIX coding-agent instructions

These instructions apply to this repository and extend workspace-level instructions. Read `docs/CEASER_CURRENT_STATE.md`, `docs/PARALLEL_DEVELOPMENT_PLAN.md`, `docs/DEVELOPER_OWNERSHIP.md`, `docs/WINDOWS_INTERFACE_CONTRACTS.md` and `docs/DEVELOPMENT_PROGRESS.md` before Windows parallel-development work. Inspect nested `AGENTS.md` files before editing their directories.

## Recover and preserve work

- Before continuing interrupted work, run `git status --short --branch`, inspect `git diff`, `git diff --cached`, recent commits and untracked files. Read untracked files directly; Git diff does not include them.
- Preserve all tracked and untracked user work. Never reset, clean, discard, overwrite or silently stash it.
- Do not assume the current-state document is current; reconcile it with source, Git and test evidence, then update it after meaningful work.
- Do not stage broad globs. Do not commit, push, switch branches, create branches, merge, deploy or publish without explicit founder authorization for that action.

## Developer ownership

- Developer 1 owns Windows GUI/application state, overlay/tray, onboarding/settings/task/session/history/memory presentation, app lifecycle and brain supervision, installer/distribution, app-facing tests, and central progress/parity/current-state documentation.
- Developer 2 owns Windows native audio/voice services, protected credential storage, privacy and consent enforcement, emergency stop and physical input interruption services, and their native service tests. Developer 2 maintains branch-local progress evidence.
- Follow the exact path ownership matrix in `docs/DEVELOPER_OWNERSHIP.md`. Do not take over or duplicate the other developer's assigned implementation.
- `clients/windows/Cargo.toml`, `clients/Cargo.toml`, `clients/Cargo.lock`, protocol/schema files, shared core modules, Python brain behavior, CI, `docs/WINDOWS_INTERFACE_CONTRACTS.md` and this `AGENTS.md` have one coordinating owner as defined in that matrix. Propose shared changes before editing; preserve protocol semantics and platform behavior.

## Branches and cross-branch review

- Normal Developer 1 implementation is restricted to `feature/windows-app` after it is created from the approved shared-contract checkpoint. The common integration branch is `feature/windows-port`; `main` and `develop` are not implementation targets.
- Developer 1 may fetch and inspect Developer 2's pushed commit history, changed paths, diffs, tests and progress. Review only; do not modify, commit to, push to, rewrite or automatically merge `feature/windows-services`.
- Test another developer's code only in an isolated detached Git worktree at an exact commit. Give it a separate Cargo/Python build directory, test data and configuration. Do not point it at user databases, credentials or active app state.
- Before integration, check ownership, shared contracts, complete rename/file inventory, manifests/lockfiles, tests, privacy/safety and merge conflicts. Integrate only after founder approval through the agreed PR flow.

## Safety, privacy and testing

- Preserve dry-run defaults, mode gates, consent checks, kill switch, physical user takeover and release-all behavior. Never activate Drive mode early or weaken safeguards.
- Safety, privacy and consent mocks fail closed. A mock cannot grant real consent, authorize desktop input or claim native functionality.
- No paid provider calls, production credentials, automated global mouse/keyboard input, or microphone capture without explicit approval. Never expose secrets from environment, logs, databases or credential stores.
- Do not execute unreviewed scripts/tests with production credentials or sensitive user data. Prefer fixture/fake providers and isolated temporary configuration.
- Relevant tests are required after application changes. Record exact command, result, OS/toolchain and limitations. Do not claim production behavior from local tests. Do not rerun broad suites without a reason.
- For a cross-branch defect, report file and line, severity, reproducible evidence and recommended correction. Do not silently patch the other developer's branch.

## Progress and release

- Developer 1 is the sole owner/editor of `docs/DEVELOPMENT_PROGRESS.md` and `docs/CEASER_CURRENT_STATE.md`. Developer 2 sends a branch-local report with task IDs, commits and evidence.
- Use only `NOT STARTED`, `IN PROGRESS`, `IMPLEMENTED`, `VERIFIED`, `BLOCKED`, and `INTEGRATED` in the central task tracker. Code presence is not verification.
- No Render or Supabase integration, product redesign, protocol redesign, macOS/Linux removal or automatic merge is in scope.
