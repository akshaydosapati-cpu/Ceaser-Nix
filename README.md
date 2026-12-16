# CEASER NIX

### One AI. Your entire computer. Natural conversation.

CEASER NIX is a desktop AI assistant project for understanding requests, observing a computer, and helping carry out tasks through conversation. The long-term goal is a shared intelligence layer with native Windows and macOS experiences.

This repository is an adaptation of an existing voice-and-screen agent codebase. Its implementation, package, executable, and some build artifacts still use the internal name `freefall`; those identifiers are intentionally retained for compatibility. The product rebrand and the universal Windows/macOS experience are not complete. This README describes the code that exists today and marks work that remains experimental or planned.

## What is implemented

| Capability | Status in this checkout |
| --- | --- |
| Python assistant and command-line interface | Implemented; installed CLI is currently named `freefall`. |
| Voice input and spoken replies | Implemented with optional microphone input and speech components. Provider, model, and operating-system support vary by path. |
| Screen capture and model-assisted computer use | Implemented in the Python brain; the default flow sends screen context to the configured provider. Dry-run is the default for CLI actions. |
| Safety checks, confirmations, interruption | Implemented across the brain and clients, with dry-run, guide/background modes, confirmations for protected actions, user-takeover handling, and an Escape stop mechanism. Exact behavior depends on client and mode. |
| macOS companion app | Swift app targeting macOS 14 or later; built from `app/`. |
| Windows client | Rust client and Windows-specific backends exist. Real Windows runtime and installer readiness have not been established by this README review. The Windows README records that real-backend validation remains outstanding. |
| Linux client | Rust client has X11 and Wayland paths. Runtime support depends on display server permissions and portals; see [client notes](clients/README.md). |
| Live multimodal mode | Preview. Provider integrations and tests exist; real-provider behavior is not asserted here. |
| MCP server | Implemented in the Python CLI; use the local safety boundary and token configuration when enabling HTTP mode. |
| Universal Windows and macOS product experience | Planned. A unified, polished product and complete cross-platform parity are not verified. |

“Implemented” describes source and available tests, not a claim that every machine, provider, permission setup, or release artifact has been verified.

## Platform status

| Platform | Current implementation | Practical status |
| --- | --- | --- |
| macOS 14+ | Swift menu-bar companion and Python brain | Primary packaged app path. Requires Apple Command Line Tools and runtime privacy permissions. |
| Windows | Rust client, shared Rust core, Windows capture/accessibility/input backends, MSI build script | Preview/under validation. The source includes real backends, but real Windows execution and release readiness must be confirmed separately. |
| Linux | Rust client with X11 and Wayland implementations; AppImage build script | Preview. X11/Wayland capability and portal support differ; consult [client notes](clients/README.md). |

CI includes platform-specific jobs, but workflow definitions do not prove that a given job has passed recently. No build or runtime test was run to prepare this README.

## How the system works

The Python brain receives voice or text input, gathers screen and accessibility context through a client, asks the selected model to plan, sends proposed commands through a safety gate, and returns events to the client. Clients own platform capture, accessibility, input posting, interruption, and display. In dry-run, proposed actions are shown without posting input.

```mermaid
flowchart LR
    U[User: voice or text] --> C[Native client]
    C -->|screen, audio, accessibility context| B[Python brain]
    B --> P[Planner and provider adapter]
    P --> G[Safety gate and task loop]
    G -->|approved commands and events| C
    C --> O[Observe result and report status]
    O --> B
    X[User confirmation, takeover, or stop] --> G
    subgraph Clients
      M[macOS: Swift]
      W[Windows: Rust]
      L[Linux: Rust]
    end
    C --- M
    C --- W
    C --- L
    P -. optional .-> R[Remote model provider]
    P -. optional .-> LM[Local model endpoint]
```

The diagram summarizes the implemented brain/client design. It does not imply complete platform parity or a finished CEASER NIX product integration.

## Architecture and repository map

```text
CEASER-NIX/
├── src/freefall/          Python brain, CLI, providers, planning, safety, voice, capture
├── app/                   Swift macOS companion and tests
├── clients/
│   ├── core/               Shared Rust client runtime
│   ├── windows/            Windows client and native backends
│   ├── linux/              Linux client and display-server backends
│   ├── protocol/           Rust protocol implementation
│   └── brain/gate/         Rust safety-gate implementation
├── protocol/              Versioned client/brain JSON protocol schema
├── tests/                 Python tests
├── scripts/               Install, packaging, benchmark, and CI helpers
├── docs/                  Project design and engineering notes
├── benchmarks/            Benchmark inputs and results
├── pyproject.toml         Python package and tool configuration
├── Makefile               Development, test, packaging, and CI targets
└── LICENSE                MIT license and retained upstream copyright
```

The Python distribution and entry point remain `freefall` in `pyproject.toml`. The Swift app and Rust crates also retain Freefall identifiers. This documentation does not rename code, packages, assets, or protocol fields.

## Local processing, providers, and privacy

The brain and clients run locally. Provider adapters support configured hosted services and compatible/local model endpoints. A local model can keep model requests on the machine, but local execution is not the default for every setup. When a hosted model is selected, screen frames, task text, and relevant accessibility context may be sent to that provider; voice may also be sent to a configured speech or live provider. Review [SECURITY.md](SECURITY.md) and the in-app disclosure before use.

The code includes a dry-run mode, a safety gate, confirmation handling for protected actions, Private-mode capture paths, masking/redaction logic, and local timing logs. Screen Recording, Accessibility, microphone, and input permissions are operating-system controlled. Do not treat the project as offline or private unless you have selected and checked the relevant local providers and settings. Avoid sharing run logs: they may contain prompts, typed text, or model output.

## Prerequisites

- **Python:** 3.11 or newer. Dependencies are pinned in `pyproject.toml`.
- **macOS app:** macOS 14+, Swift 6+, and Apple Command Line Tools (`xcode-select --install`). Full Xcode is not required by the install script.
- **Windows and Linux clients:** Rust toolchain 1.98.1 is used by the workspace/CI configuration. Platform SDKs, display servers, and accessibility/portal dependencies may be required for native runtime paths.
- **Optional:** `uv` can create the Python environment and install pinned packages. Microphone input and local speech recognition use optional dependencies described in `pyproject.toml`.

## Install and run

The repository's `scripts/install.sh` supports macOS only. From the checkout root on macOS, it creates the local Python environment and builds the companion app:

```sh
scripts/install.sh
open app/build/Freefall.app
```

To install only the Python brain, use `scripts/install.sh --brain`. To run the no-key scripted demo from the installed environment:

```sh
make demo
```

For Python development, the setup documented in [CONTRIBUTING.md](CONTRIBUTING.md) is:

```sh
uv venv --python 3.12 .venv
uv pip install --python .venv/bin/python -e ".[dev]"
.venv/bin/python -m pytest
```

On Windows, the documented Python setup is:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -e ".[dev]"
.\.venv\Scripts\python.exe -m pytest
```

The Windows and Linux Rust clients are in the workspace. Their commands and platform limitations are documented in [clients/README.md](clients/README.md) and [clients/windows/README.md](clients/windows/README.md). A cross-platform Rust build does not imply that native interaction works on the current host.

## Development commands

Run from the repository root. These commands are defined by the root `Makefile`:

| Command | Purpose |
| --- | --- |
| `make demo` | Offline scripted dry-run demonstration. |
| `make doctor` | Check local runtime configuration and report setup issues. |
| `make test` | Python and Swift tests (Swift requires macOS toolchain). |
| `make test-clients` | Rust client and protocol tests. |
| `make test-protocol` | Validate shared protocol behavior across brain and clients. |
| `make ci` | Configured merge gate: lint, schema, Python, Rust, Swift, and security checks. |
| `make app` | macOS Python brain plus Swift app installation/build. |

No command above was executed for this README change. See [CONTRIBUTING.md](CONTRIBUTING.md) for test isolation and contribution rules.

## Configuration

`.env.example` lists optional provider key names and configuration overrides. Copy it to `.env` only for local development and set values through a shell or secret manager; the example file contains no credentials. The Python configuration reads keys from the process environment at call time. Do not commit `.env` or put keys in issues, logs, or screenshots.

Provider key names shown in `.env.example` include `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY`, `DEEPSEEK_API_KEY`, `AI_GATEWAY_API_KEY`, `OPENAI_COMPATIBLE_API_KEY`, and `TYPESAFE_API_KEY`. Optional settings use the `FREEFALL_` prefix because that is the current internal configuration namespace; consult `src/freefall/config.py` for supported fields and defaults rather than assuming every environment variable is active.

## Safety and emergency stop

- CLI execution defaults to dry-run; live input requires the live option and confirmation.
- The planner's commands pass through the safety gate before execution.
- Protected operations can require confirmation. Guide mode does not post input.
- Clients implement stop and user-interruption paths; Escape twice is the stop gesture in the current client design. Exact takeover behavior varies by mode and platform.
- Private mode is intended to limit capture to a selected application. If the client cannot safely identify or capture the target, platform paths may fail closed.
- Review [SECURITY.md](SECURITY.md) for the project's security notes and responsible vulnerability reporting.

These are source-backed design and implementation descriptions, not a guarantee that every platform backend or release has passed real-device testing.

## Testing and CI

Tests are present for Python brain behavior, protocol compatibility, Swift app behavior, Rust clients, and selected platform paths. CI is configured in `.github/workflows/ci.yml`; release and security workflows are also present. Test definitions and CI configuration are not test results. Check the repository's current workflow run before relying on a specific pass/fail claim.

```sh
make test
make test-clients
make ci
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for platform-specific checks and the offline-testing rules. The complete suite was not run as part of this documentation update.

## Roadmap

The product direction is to complete the CEASER NIX identity and deliver a consistent natural-conversation assistant across Windows and macOS. Practical work includes:

1. Complete product branding and user-facing documentation without breaking existing package, protocol, or installer compatibility.
2. Validate Windows native capture, accessibility, input, interruption, and packaging on real Windows systems.
3. Complete cross-platform feature parity and clearly state permission and display-server requirements.
4. Expand end-to-end verification of multi-step tasks, cancellation, recovery, and confirmation paths.
5. Measure real-provider latency and reliability before publishing performance claims.

This is a work map, not a schedule or claim that these capabilities are complete.

## Contributing

Contributions should preserve the safety boundary, keep tests offline, avoid real screen/input actions in automated tests, pin dependency versions, and never include secrets. Read [CONTRIBUTING.md](CONTRIBUTING.md) before making changes. Use the existing package and platform identifiers unless a separately reviewed migration changes them.

## License and acknowledgements

The repository includes an MIT license in [LICENSE](LICENSE). Its existing copyright notice credits **Freefall contributors**; that notice is retained to preserve the source's license and attribution. The current codebase and dependency manifests still carry upstream identifiers during the adaptation. Third-party components and their licenses remain governed by their respective projects; consult the dependency manifests and platform packaging files before redistribution. The optional Dexter pointer integration is not bundled and has separate Apache-2.0 terms, as described in the source project's documentation.
