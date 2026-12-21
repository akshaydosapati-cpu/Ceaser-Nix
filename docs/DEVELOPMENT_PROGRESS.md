# Windows development progress

Central tracker owner: **Developer 1**. Developer 2 supplies their own branch-local report and commit references; do not concurrently edit this file.

Baseline: Phase 2 commit `08f3750661774a0c1ce282e3e5105fa86adb6cba` on `feature/windows-port`. Preparation found uncommitted Phase 3 changes in the shared checkout; see `docs/CEASER_CURRENT_STATE.md`. The statuses below distinguish code presence from verification.

| ID | Task | Owner | Depends on | Status | Evidence / blocker | Associated commit |
| --- | --- | --- | --- | --- | --- | --- |
| P0-01 | Establish Win32 framework decision and ownership boundaries | Developer 1 | Phase 2 baseline | VERIFIED | Framework, ownership map, branch split and sibling worktrees were reviewed at shared checkpoint `091e01e4edd4df5f39674d13b36103fee63297ba`. | Shared checkpoint |
| P0-02 | Freeze native-service and app contracts | Both; Developer 1 maintains shared copy | P0-01 | VERIFIED | Founder-approved app/service interface and ownership baseline is recorded in `WINDOWS_INTERFACE_CONTRACTS.md`. Developer 2 implementation has not yet been observed on the remote services branch. | Shared checkpoint |
| APP-01 | Basic native window, consent prompt, dry-run task, settings placeholder, tray and brain lifecycle | Developer 1 | Phase 2 baseline | IN PROGRESS | `cargo build --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin ceaser-nix-windows-desktop` passed. Windows client library tests passed 47/47; core tests passed 51/51. A scratch GUI run with local `fake:demo` and debug-only synthetic client displayed task output and completion; no real screen capture or global input occurred. Normal app quit closed the owned brain and removed its scratch control file. Restart/failure injection, tray interaction, MSI, and capture API runtime remain unverified. | None; changes uncommitted |
| APP-02 | Overlay, onboarding, settings panes, history/memory, voice controls and user-facing error recovery | Developer 1 | P0-02, APP-01 | IN PROGRESS | Added brain-ready gating, lost-connection status, a restart action, output reader joining, and temporary in-session task history. Overlay, first-run onboarding, native settings panes, persistent history/memory UI, voice UI and global activation shortcuts remain unimplemented. | None |
| SVC-01 | Windows audio capture/playback adapter | Developer 2 | P0-02 | NOT STARTED | No Developer 2 implementation or branch-local progress report has been observed on the remote services branch. Existing Python and macOS paths are references. | None |
| SVC-02 | Windows protected credential service | Developer 2 | P0-02 | NOT STARTED | No Windows credential service verified. | None |
| SVC-03 | Native consent/privacy enforcement | Developer 2 | P0-02 | NOT STARTED | Existing shared safety/capture guards and macOS disclosure logic are references; Windows UI consent prompt alone is not enforcement. | None |
| SVC-04 | Emergency stop and physical user interruption service tests | Developer 2 | P0-02 | NOT STARTED | Existing Rust `Monitor`, `InputArbiter` and kill switch are reusable. Assigned service-level work and branch do not yet exist. | None |
| INT-01 | Integrate Developer 2 services with app/session state | Developer 1 | APP-01, SVC-01..04 | NOT STARTED | Wait for approved PR and interface review. | None |
| REL-01 | Release packaging and parity verification | Developer 1 | APP-02, INT-01 | NOT STARTED | MSI has not been built/installed; do not release from the current state. | None |

Allowed status terms: NOT STARTED, IN PROGRESS, IMPLEMENTED, VERIFIED, BLOCKED, INTEGRATED. Use VERIFIED only with named test command/evidence and environment; use INTEGRATED only after an approved merge and integration checks.
