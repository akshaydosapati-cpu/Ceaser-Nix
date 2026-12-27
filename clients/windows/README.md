# CEASER NIX for Windows

## Desktop application (Phase 3 in progress)

The native Windows desktop shell is built from the same Rust Windows package
and runs beside the existing native client. It starts the Python brain on
loopback when needed, connects tasks through the existing Windows client and
shows task output in a native window. It currently exposes dry-run only and
asks before each task uses the configured screen path. Run stays disabled until
the local brain is ready. The app reports a lost local connection and offers a
brain restart action. Closing hides the window when the tray or global shortcut
is available; Quit from the tray shuts down the brain started by this app. A
compact topmost mode uses the same input, task and connection state. Ctrl+Alt+
Space toggles assistant visibility when the OS grants the registration. If the
shortcut is unavailable, the app reports that in its status line and remains
usable through the window and tray. A named per-session mutex prevents another
app instance from launching a duplicate brain/window/tray; a repeated launch
brings the existing window forward.

Task history is read from and written to `%LOCALAPPDATA%\CEASER NIX\history.json`
in the existing macOS-compatible TaskRecord format. The history view shows up
to 20 tasks and a bounded amount of task output; the file retains at most 200
records. The brain has no persistent task-history database in this path: its
session task store is in-memory. The app file supplies durable history across
app restarts and is owned by the Windows shell.

The Memory view is read-only. It reads the existing version 1 memory file at
`%USERPROFILE%\.ceaser-nix\memory.json`, falling back to
`%USERPROFILE%\.freefall\memory.json` only when the CEASER NIX directory does
not exist. It displays the stored preferences and tasks locally; it does not
send them to the brain or change the file. Missing, empty, unreadable, corrupt
and unsupported-version files are reported in the view. The brain protocol
still provides session-scoped `memory.set`, not a memory-read endpoint.

On the Windows development host, an isolated-profile test completed one
`fake:demo` dry-run with the debug-only synthetic client. The test verified
local brain startup, visible task output and completion, history display and
reload after app restart, Memory view rendering from fixture data,
duplicate-launch handling, and cleanup on Quit. The synthetic client captured
no real screen or microphone. Native capture, live providers, screen-reader
behavior, and other Windows versions remain unverified by this test.

Founder-provided native capture E2E evidence from an interactive PowerShell
session passed `full_screen_capture_sends_the_primary_display`: 1 passed, 0
failed, 0 ignored, 3 filtered; a 1920×1080 frame was captured and the test
completed in 0.72 seconds. The founder ran:

```powershell
$env:CEASER_NIX_WINDOWS_E2E = '1'
rustup run 1.98.1 cargo test --locked --offline --manifest-path clients\Cargo.toml -p ceaser-nix-windows --test e2e_windows --target x86_64-pc-windows-msvc full_screen_capture_sends_the_primary_display -- --exact --nocapture
```

This is founder-provided evidence, not a test executed by Codex. A separate
Codex normal-client GUI attempt failed before sending a frame when Windows
Graphics Capture support detection returned `0x80070424`; its cause remains
unproven. No capture code change or fallback was made. A complete GUI task
through native capture and a real AI provider remain unverified.

Windows SDK and the MSVC developer environment are required. From the
repository root, build both native executables with:

```cmd
cargo build --locked --manifest-path clients\Cargo.toml -p ceaser-nix-windows --bin ceaser-nix-windows --bin ceaser-nix-windows-desktop
```

Run the GUI with:

```cmd
clients\target\debug\ceaser-nix-windows-desktop.exe
```

For a development brain, `CEASER_NIX_PYTHON` can point to the Python
interpreter containing the CEASER NIX package and pinned dependencies. The
packaged MSI places the standalone interpreter at `brain\python\python.exe`.
Provider choices and non-secret settings continue to use the brain's existing
configuration; provider credentials belong in the provider's environment
variable and are not saved by this shell.

On first launch, when neither a provider config nor `CEASER_NIX_PROVIDER` is
present, the app offers a welcome/setup prompt and can open provider settings.
Declining it saves `%LOCALAPPDATA%\CEASER NIX\onboarding-complete`, so the
welcome prompt does not repeat. This is a dismissal marker, not a permission
grant or completed provider setup.

The desktop shell is still under implementation. Provider/model settings are
available in a native editor for the existing `~/.config/ceaser-nix/config.toml`;
provider keys are not collected or stored by the shell. The voice demo cycles
synthetic UI states only and never accesses audio devices. The privacy view
describes the per-task prompt and Stop behavior; service-enforced grants and
revocation are not implemented. Drive mode remains
unavailable. A debug-only local
UI test mode can use synthetic fixture input; release builds ignore that mode.
See [`../../docs/WINDOWS_FEATURE_PARITY.md`](../../docs/WINDOWS_FEATURE_PARITY.md)
for the current feature mapping and verification boundary.

The Windows client: the shared Rust core (`../core`) plus real Windows
backends. One binary, `ceaser-nix-windows`, talks to the brain over the loopback
WebSocket like the macOS app does.

```
ceaser-nix-windows [--brain ws://127.0.0.1:8765/v1/session] [--text "..."]
                 [--mode dry-run|background|guide] [--private APP] [--seconds N]
ceaser-nix-windows --fake ...      # fake backends, any OS: nothing captured or touched
```

Dry-run is the default. Full screen is the default capture scope; `--private
APP` (the executable name, e.g. `notepad`) binds the session to the topmost
running instance of that app (pid plus process creation time). The client
prints what it shares before the first frame, and Windows draws its yellow
capture border around it while the run lasts. Esc twice stops everything.

Command results and replies go to stdout. The exit status is 0 when the task
is done, when you stopped it with Esc twice, or when there was no `--text`
(a connection check); 1 when the brain stopped the task, `--seconds` ran out
first or the run failed (no brain, for one), with the reason on stderr; 2 for bad arguments, including a blank
`--text`. The Linux client (`ceaser-nix-linux`) shares this runner.

If every build script fails on Windows with `LNK1104: cannot open file
...build_script_build-*.exe`, the checkout path is too long: files under
`clients\target` add about 130 characters, and the linker cannot open paths
over 260. Clone to a shorter path, or point Cargo at a short folder for the
session:

```powershell
$env:CARGO_TARGET_DIR = "C:\ft"
```

## What each part does

| Part | Windows API | Decisions (tested on any OS) |
|---|---|---|
| Process identity, window list | `OpenProcess` + `GetProcessTimes` (exited processes refused), `EnumWindows`, `IsWindowVisible`, `IsIconic`, `DWMWA_CLOAKED`, `DWMWA_EXTENDED_FRAME_BOUNDS` | `winlist.rs` |
| Capture, full screen | Windows.Graphics.Capture monitor item, D3D11 staging readback, WIC JPEG | `frame.rs` (crop, downscale to 1920 wide) |
| Capture, Private mode | one capture item per top-level window of the target, composited on black; no window or a failed window capture means no frame; `Frame.owner` is the target | `frame.rs` (composite), `winlist.rs` (paint order) |
| Accessibility | `IUIAutomation`, `ElementFromHandleBuildCache` on the target's windows, one cache request (control view, subtree) | `uia.rs` (`to_ax`, rect mapping, re-locating an element) |
| Secure fields | `IsPassword` cached; the value is never in the cache request and is read afterwards for plain fields only, never for a password field or under one; a password field is never acted on by element | `uia.rs` (`reads_value`, `plan_act`) |
| Act, background | `InvokePattern`, `TogglePattern`, `SelectionItemPattern`, `ExpandCollapsePattern`, `ValuePattern.SetValue`, `SetFocus`; raw lines as messages posted to the target's own windows (`WindowFromPoint` checked against the target; keys go to the target thread's focus window, or, when Windows reports none because the app is in the background, its caret window, active window, then topmost window). The pointer never moves. Shortcuts with modifiers need drive mode. | `uia.rs` (`plan_act`), `background.rs`, `winlist.rs` (`first_window`) |
| Act, drive | `SendInput`, every record tagged `EVENT_TAG` in `dwExtraInfo`; refused while the user holds left or right Shift, Ctrl, Alt or Win (keys the agent holds itself are left out); in Private mode every point and press must be on the target's window and keys go out only while it is in front; punctuation through `VkKeyScanExW` on the foreground layout | `keys.rs` (`drive`, `modifier_guard`, `require_on_target`) |
| Held keys and buttons | what the agent holds (`hold control`, `hold mouse`) is tracked and let go of on Esc twice, takeover, `release all`, a `SendInput` that Windows cuts short (including a character left half typed) and exit; `computer.input.nack` lists what was released | core `plan::Held`, `Input::release_all`; `keys.rs` |
| Esc twice, takeover | `WH_KEYBOARD_LL` and `WH_MOUSE_LL` on their own thread, never swallowing input; the session polls them between brain messages and before every command; if the hook loop fails (`GetMessageW` returns -1) the session stops as if Esc was pressed twice | `hooks.rs`, core `safety.rs`, `session.rs` (`poll_user`) |

Esc twice stops the session in every mode. Takeover (user input interrupting
the agent) applies while commands run or the agent holds a key or button,
and not in background or guide mode, as in the macOS app: the rest of the
batch never runs and held keys are let go.

Esc twice may not reach CEASER NIX while a window running as administrator
has focus: Windows does not pass input meant for an elevated window to a
non-elevated process's hooks. Click a normal window first, or close the
terminal running `ceaser-nix-windows`. The client says so before the first frame.

Drive mode needs a consent UI the headless binary does not have, so
`ceaser-nix-windows` refuses `--mode drive` today (TODO in
`clients/core/src/runner.rs`). The drive fixes above are tested with fakes on
any OS and, on the Windows runner, by `tests/e2e_windows.rs`; none has run on
a real desktop yet.

The session sends `platform: "windows"` in `session.create`, so the brain plans
ctrl shortcuts (`cmd` is the Windows key there), the safety gate confirms
Shift+Delete and checks other combos for risk, and typed text goes through
the Windows shell deny rules.

Coordinates: the client is per-monitor DPI aware (v2), so global points are
physical pixels and every display reports scale 1. Full-screen capture uses
the primary monitor (display 1). At startup, `--private APP` picks the monitor
showing the largest part of the app's topmost visible window. It stays on
that monitor for the session. If you move the app to another monitor, start
a new session there.

## Tests

```
make test-windows      # every decision above, on any OS
make check-windows     # the real backends type-check for x86_64-pc-windows-msvc, warnings denied
make test-clients      # plus the real brain: tests/brain_platform.rs checks ctrl is planned for this client
```

`tests/e2e_windows.rs` runs on a real Windows desktop only (the
`windows-latest` CI job sets `CEASER_NIX_WINDOWS_E2E=1`): it starts the brain
with a scripted fake model and the fixture app (`src/bin/fixture.rs`: a Name
field, a Password field holding a known secret, a button), binds to the
fixture in Private mode, types into the field and presses the button through
UI Automation, and checks that the fixture saw the press, the secret never
appeared in any tree, every read and frame was the fixture's, a full-screen
frame is a JPEG of the primary display, and the hooks turn the user's Esc
twice into a stop while ignoring the agent's own tagged Esc.

## Windows runtime verification

On the current Windows host, the native Windows Graphics Capture E2E and the
FixtureApp-targeted UI Automation E2E have passed using the scripted fake
brain. The fixture test types into and presses controls in FixtureApp only.
These results verify the tested capture path and fixture interaction; they do
not establish that every UI Automation pattern, background message path,
multi-monitor/DPI scenario, or MSI installation works across Windows systems.

The global Escape-hook E2E and Drive-mode input tests have not been run because
they exercise global desktop input. Drive mode is refused by the headless
client until a consent UI is available. The `windows-latest` CI job is
independent of these local verification results.

## Packaging

`packaging/build-msi.ps1` builds `CEASER NIX-<version>-x64.msi` (WiX 5, pinned):
the release client in `bin\` (added to PATH), a standalone CPython in
`brain\python\` checked against the SHA-256 you pass, the brain installed into
it from this checkout with its exactly pinned dependencies (wheels only), and
`ceaser-nix-brain.cmd` to start it on loopback. No path of the build machine
ships: the client is built with `--remap-path-prefix` for the checkout and
the cargo home, pip installs with `--no-compile`, `direct_url.json` and the
`Scripts\` launchers are removed, byte-code is compiled once with
`python -B -m compileall -f -s <stage> -p brain\python --invalidation-mode unchecked-hash`,
the brain runs with `-B`, and the build fails if any staged file still names
the checkout, the stage folder or the cargo home. It builds a file; it does
not sign, upload or publish. The `windows-msi` CI job runs it when the
`CEASER_NIX_PY_URL` and `CEASER_NIX_PY_SHA256` repository variables are set.

```
pwsh clients/windows/packaging/build-msi.ps1 -PythonUrl <install_only archive URL> -PythonSha256 <hex>
```
