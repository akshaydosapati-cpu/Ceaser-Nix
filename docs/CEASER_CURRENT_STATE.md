# CEASER NIX Current State

Last verified: 2026-12-16

## Active work

Phase 1 Windows baseline verification was completed on branch `feature/windows-port`. Phase 2 has not started.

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

Preserve existing user-approved CEASER-NIX naming changes. Continue remaining Windows conversion phases on `feature/windows-port` only after explicit approval. Merge into `develop` or `main` only after separate approval. Global input and Gemini network checks remain pending approval.
