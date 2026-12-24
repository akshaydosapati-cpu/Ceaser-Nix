# Developer 2 Branch Progress

| Module / task | Status | Implementation and evidence | Remaining limitation |
| --- | --- | --- | --- |
| M01 / P0 Production-safe mocks | VERIFIED | Test grant fixtures are test-only; fake sinks remain isolated; --fake requires test-fakes. The M01 blanket Drive/Live disables were reverted. | Complete server-issued grant lifecycle is still a shared dependency. |
| M03 / SVC-02 Credentials | IMPLEMENTED | In-memory fake store CRUD/redaction and account validation pass. DPAPI-backed per-user Windows store exists behind cfg(windows); replacement uses a same-directory temporary file. | Dummy/DPAPI runtime evidence is not available in this environment. |
| M04 / SVC-01 Native audio | IN PROGRESS | Audio chunk, format, 32-chunk bounded fake queue, cancellation, 24 kHz mono playback validation and native fail-closed adapter are implemented. | Native WASAPI capture/playback implementation is not available yet. |
| M05 / SVC-01 Voice pipeline | IMPLEMENTED | Existing voice event mapping, transcript partial/final mapping, malformed event/format rejection and fake playback lifecycle pass unit tests. | Hardware and live-provider integration remain gated. |
| M06 / SVC-03 Privacy and consent | IMPLEMENTED | Default deny, malformed disclosure, revoked state, expiry, destination change and excluded target tests pass; test grants are cfg(test). | Application-level capture/transmission boundary integration still needs shared wiring. |
| M07 / SVC-04 Emergency interruption | IMPLEMENTED | Escape-two, tagged input, physical takeover, monitor loss and idempotent emergency stop pass unit tests. | Real global hooks/input remain opt-in and unrun. |
| M08 / Native engine | IMPLEMENTED | Interactive full-screen capture and capture-HRESULT evidence are recorded. | DPI/multi-monitor/window-binding runtime matrix remains incomplete. |
| M09 / Regression delivery | IN PROGRESS | Windows 61-test suite and shared core suite pass. Standalone harness interfaces exist in service modules. | A complete standalone integration executable and more native evidence remain. |

## M01 safety regression correction

### Root causes

- macOS Drive was disabled by changing effectiveMode to force every Drive request to Background and removing the SessionConfig/ClientSession driveConsent field and wire payload.
- Real Live providers were disabled by adding a Python live_start guard that rejected every provider not prefixed with fake:. This was also inconsistent with the existing macOS disclosure gate.
- The six shared-core session_fake failures followed because drive_session stopped supplying authorised test consent and check_mode was changed to deny all Drive commands.

### Correction

- Restored the existing boolean consent mechanism in Rust, Python, Swift app state and ClientSession wire payloads.
- Restored missing consent to deny, valid consent to allow within existing mode/safety checks and Windows headless Drive refusal.
- Restored real Live provider startup behavior. Live remains gated by existing macOS disclosure consent and voice-local rules.
- Kept native test fixtures and --fake compilation out of production; native consent/privacy services remain fail closed.

## Six session_fake results

| Test | Original purpose | Result |
| --- | --- | --- |
| escape_twice_releases_what_the_agent_holds | Escape/takeover releases held Drive keys | Passed |
| a_failed_post_releases_and_so_do_release_all_and_exit | Cut-short posts release held inputs | Passed |
| a_stop_mid_drag_lets_go_where_the_button_went_down | Stop/exit releases a held drag | Passed |
| the_runner_loop_sees_takeover_while_the_agent_holds_a_key | Runner observes physical takeover while a held key is active | Passed |
| takeover_fires_while_a_batch_runs_and_the_rest_never_runs | Takeover cancels remaining commands and releases held input | Passed |
| stop_cuts_a_wait_short_and_drops_what_follows | Stop cuts wait and drops later commands | Passed |

## Validation evidence

- `cargo test --locked --manifest-path clients/Cargo.toml -p ceaser-nix-client-core --test session_fake`: 21 passed, 0 failed.
- `cargo test --locked --manifest-path clients/Cargo.toml -p ceaser-nix-client-core`: 21 unit, 6 brain E2E, 21 session_fake and 3 protocol tests passed.
- `cargo test --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --lib`: 62 passed, 0 failed.
- `cargo build --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows`: passed.
- `cargo check --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --features test-fakes`: passed.
- `cargo check --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --no-default-features`: passed.
- Focused Python consent/Live/privacy tests: passed command and focused selection.
- Native interactive full-screen JPEG capture: previously reported passed 1920x1080.

## Shared dependency requests

No protocol expansion is required for M01 correction. A complete grant lifecycle needs:

- Session-level, server-issued scoped grant identity rather than a client boolean.
- Grant fields bound to session, media, scope, recipient, purpose, expiry and revocation.
- Protocol review for session.create/client.state/live.start grant references.
- Shared core and Python validation at the enforcement boundary.
- Developer 1 ownership and approval for protocol, core, brain and app changes.

## Formatting debt

Workspace-wide rustfmt identified pre-existing formatting differences in:

- `clients/brain/gate/tests/parity.rs`
- `clients/core/tests/brain_e2e.rs`

Those shared files were not modified. Changed Developer 2 Rust files were formatted independently.
