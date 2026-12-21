# CEASER NIX Current State

Last verified: 2026-12-17

## Active work

Phase 1 Windows baseline verification was completed and accepted on branch `feature/windows-port`. Phase 2 product identity migration is implemented for review on the same branch. No commit or push was made.

## Verification

- Python full suite: 2,733 passed, 2 failed, 80 skipped. The remaining failures are the Linux AppImage installer test run through MSYS on Windows (Windows-style temporary path rejected) and the Windows cursor/display test when run inside the restricted sandbox (`GetCursorPos`, access denied). The latter passed outside the sandbox; the installer test is not a Windows application test.
- Rust workspace: 154 reported passed, 0 failed, 0 ignored, 0 filtered. Four Windows E2E tests in that workspace invocation were opt-in guards and did not exercise desktop behavior.
- Windows target workspace/all-target compile check passed with Rust 1.98.1, MSVC and warnings denied.
- Native Windows Graphics Capture passed outside the sandbox on Windows build 26300.10253. The sandbox returned `0x80070424` during support detection; the environment, not the host capture stack, caused that failure. Capture error reporting now preserves the actual HRESULT.
- The opt-in capture-only E2E and the approved FixtureApp UI Automation E2E passed. Global Escape-hook and Drive-mode input E2Es were not run because they send global desktop input.
- Fake-provider brain/client dry run negotiated protocol `freefall/0.2`, completed five acknowledged commands, shut down with exit code 0, removed its control endpoint, and left no listener/process behind.
- A Windows brain shutdown defect was fixed: closing the app's stdin now cancels and gathers the server task so its control endpoint is cleaned up.
- The Windows control bridge test's recursive listener stub was corrected, and the former known-failure skip was removed; the test now passes.

## Remaining verification limits

- Gemini network validation was not run. No Gemini credential was present and no paid API call was authorized.
- Global Escape interruption, Drive-mode input, physical-user interruption, and DPI behavior above 100% remain unverified.
- Windows ACL-specific equivalents for POSIX permission tests do not exist in the current test coverage. The suite also skips POSIX-only paths, macOS-only utilities, and optional Codex-provider tests on Windows.
- Idle client RSS was not isolated from startup; the measured dry-run client peak was 73.9 MiB. Brain idle RSS was approximately 4.1 MiB. See the Phase 1 verification report in the task record for timings and command details.

## Working tree and next action

The complete CEASER NIX identity migration was applied across the Python distribution/imports/CLI, Rust crates and Windows binary, Swift package/bundle metadata, packaging scripts, release workflows, docs, and compatibility boundaries. Old config/data locations, package and command aliases, environment names, MCP aliases, credential identifiers, and the `freefall/0.2` protocol/schema identifiers are retained where needed for compatibility. The MIT `LICENSE` remains unchanged.

## Phase 2 verification (2026-12-17)

- Python package install/import check passed in the existing `.venv`: imports `ceaser_nix` and the legacy `freefall` compatibility package; CLI reports `ceaser-nix 0.2.0`.
- Full Python suite (default shell PATH): 2,730 passed, 73 skipped, 1 failed in 283.56 seconds. The failure was `tests/test_windows_display.py::test_windows_displays_and_cursor_are_physical_pixels`. Its four-test file passed both in the sandbox and outside it on focused reruns. This matches the known sandbox-sensitive `GetCursorPos` path from Phase 1, but the full-run traceback was not retained, so this particular occurrence cannot be conclusively attributed to that HRESULT. The full suite was not repeated.
- Phase 1/2 test-node comparison used an archive of commit `bf92abcc95bab3aa9cef3fccfc0e859c1da32c75`: Phase 1 collected 2,815 nodes; Phase 2 collected 2,803 plus one module-level skip in the default environment (2,804 test outcomes). The 11-outcome difference is because `sh` was absent from PATH: it suppresses 14 installer cases and contributes one module-level skip. With existing Git Bash on PATH, all 14 cases collect (6 passed, 8 skipped); Phase 2 then has 2,817 test cases, exactly two more than Phase 1.
  - The 14 shell-installer cases absent from default collection were `test_bad_hash_keeps_the_existing_install`; `test_bad_or_missing_hash_installs_nothing[bad|malformed|missing]`; `test_good_hash_installs_the_app`; `test_good_hash_replaces_an_older_install`; `test_linux_bad_hash_installs_nothing`; `test_linux_good_hash_installs_the_appimage`; `test_linux_other_arch_is_refused`; `test_missing_release_fails`; `test_script_runs_only_from_its_last_line`; `test_shellcheck_clean`; `test_unrendered_template_refuses_to_guess_a_repo`; and `test_windows_prints_the_msi_link`. They were not deleted or weakened.
  - Renamed parameter IDs: `FREEFALL_DISPLAY-main` → `CEASER_NIX_DISPLAY-main`, `FREEFALL_FPS-fast` → `CEASER_NIX_FPS-fast`, `FREEFALL_MAX_TURNS-abc` → `CEASER_NIX_MAX_TURNS-abc`, `Freefall.dmg` → `CeaserNix.dmg`, and `Freefall, stop.` → `CEASER NIX, stop.`. Added `test_ceaser_environment_value_wins_and_legacy_prefix_falls_back` and `test_existing_legacy_data_dir_is_used_without_moving_it`. No tests were consolidated or removed.
- A migration-introduced indentation defect in the Python capture worker caused cascading test failures on the initial rerun. It was fixed, the affected 12-file regression group passed, and the subsequent full-suite result above contains no capture-worker failures.
- Rust workspace command `cargo test --locked --manifest-path clients/Cargo.toml --workspace --all-targets`: 154 passed, 0 failed. In that run the six opt-in brain E2Es and four opt-in Windows desktop E2Es were guard-only because their environment variable was absent; no-op test bodies do not represent exercised desktop behavior.
- With `CEASER_NIX_PYTHON` set to the isolated environment, all 6 Rust fake-brain/client E2Es and the Windows platform-negotiation test passed. The release Windows executable built at `clients/target/release/ceaser-nix-windows.exe` (1,082,368 bytes).
- The explicitly approved native screen-capture E2E and FixtureApp-targeted UI Automation E2E each passed outside the sandbox. Capture inside the sandbox still fails at support detection with `0x80070424`. Global Escape-hook and Drive-mode input E2Es were not run.
- Product-path regression tests, pointer tests, speech-command tests, and release-file tests passed (49 passed). Release and CI workflow YAML parses successfully. No CI or release workflow was run.
- A separate clean venv installed the built `ceaser-nix` wheel and all declared runtime dependencies using the existing pip cache. Imports resolve from that venv's `site-packages`; `pip check` passes; `mcp` and `mss` import; `ceaser-nix` and the intentional `freefall` command both report `ceaser-nix 0.2.0`. No Freefall distribution metadata was present in the clean venv. The editable install initially exposed ignored source-tree `freefall.egg-info`; the non-editable wheel check isolated this correctly without changing the existing `.venv`.
- With that clean Python installed, all 6 fake-brain/client Rust E2Es and Windows platform negotiation passed. The renamed release Windows executable then connected directly to a local fake brain at an explicit loopback WebSocket URL, completed five acknowledged dry-run commands, returned exit code 0, and the brain exited 0 after stdin closed. The client used `--fake`; no screen capture or desktop input occurred.
- Updater tests passed against local fake-release fixtures. A clean-install update check returned `no_key` with `releases_url: None`; no live release infrastructure was contacted. The shipped key list is empty, CEASER's repository slug is configured, and signature verification remains mandatory whenever keys are present. No signing key was created.
- Temporary-path storage/config/environment regression tests passed (19 passed, 7 platform/permission skips). The new prefix wins over the legacy prefix, old data paths are read without moving data, and no credential migration was executed against a real keychain or user profile.
- The updater points at the CEASER NIX repository but `src/ceaser_nix/update_keys.json` contains no signing keys. Update checking therefore returns `no_key` without contacting the release feed, and downloads cannot be verified or installed. Its `freefall-update.json` manifest name remains a format-compatibility identifier.
- The macOS app bundle metadata statically names `CEASER NIX.app` and `com.ceaser.nix`. Swift compilation/runtime and macOS persistence migration were not verified on this Windows host. Linux native runtime and AppImage packaging were also not verified.
- No Gemini or other paid provider call was made. No credentials were present or exposed.

### Remaining `Freefall` identifiers

- **Required legal attribution:** `LICENSE` retains its original `Freefall contributors` copyright notice.
- **Compatibility:** the `freefall` Python import/command, `FREEFALL_` environment fallback, old config/data locations, keychain/UserDefaults identifiers, MCP tool aliases, old voice invocation phrase, `freefall/0.2`, the protocol schema filename/URN, and `freefall-update.json` are intentionally retained to avoid breaking existing installations or wire formats.
- **Historical:** the old v0.2.0 release notes remain with a clear historical-upstream notice. Former docs routes now show a short CEASER NIX retirement page. Unused inherited logo/GIF assets remain in the repository but are no longer shown by those pages.
- **Internal source/test names:** some comments, test fixture labels, and OS event/thread identifiers retain the old token where they are internal labels and changing them could affect test expectations or compatibility. No remaining product-facing Freefall marketing page or upstream release URL was found in the active docs and release workflows.

The worktree currently reports 255 modified tracked paths, 247 deletions, and 15 collapsed untracked directories containing 252 files. All 247 deleted paths have a present renamed counterpart. Of the 252 untracked files, 249 correspond to renamed/copied paths and 3 are new (`src/ceaser_nix/env.py`, `src/ceaser_nix/paths.py`, and `tests/test_identity.py`). App source/test trees, native clients, package resources, and Linux/Windows packaging files account for the path moves. App and docs asset files were not deleted; retired pages no longer reference the inherited web graphics. No paths are staged.

## Remaining work and limits

Review the full uncommitted Phase 2 diff before approval. Do not begin Phase 3 until that review. The full Python suite's intermittent Windows display failure needs a clean repeat on an unrestricted Windows session. macOS and Linux runtime/packaging need their respective hosts. Global-input interruption and Drive-mode tests remain unrun by design. Preserve the user's existing uncommitted changes; do not commit, push, or merge without separate approval.
