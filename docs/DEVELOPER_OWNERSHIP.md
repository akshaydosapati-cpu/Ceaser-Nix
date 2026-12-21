# Windows parallel development ownership

Ownership applies to implementation branches based on the approved shared-contract checkpoint. Existing source APIs are reused. Each path has one responsible owner; proposed changes from the other developer require review and coordination.

## Developer 1 — Windows app and integration

| Owned area | Exact paths | Responsibility |
| --- | --- | --- |
| Native shell, overlay, tray, shortcuts and application state | `clients/windows/src/bin/desktop.rs`; proposed `clients/windows/src/desktop/**` | Own GUI lifecycle and user-visible state. Keep native services behind Developer 2 contracts. |
| App-owned GUI tests | `clients/windows/tests/windows_app_*.rs`; proposed desktop module unit tests | Test UI/session presentation with fakes; no global input without explicit approval. |
| Brain process and application lifecycle orchestration | `clients/windows/src/bin/desktop.rs`, proposed `clients/windows/src/desktop/**` | Start/monitor only owned children, dispatch service lifecycle calls and join workers. |
| Current task progress UI adaptation | `clients/core/src/runner.rs` | Developer 1 owns the present output callback adaptation. Shared session/safety semantics remain coordinated. |
| Installer and packaging | `clients/windows/packaging/**`, `clients/windows/README.md` | Own installer/build integration and stage Developer 2 outputs only after coordinated approval. |
| Central parity/progress/current state | `docs/WINDOWS_FEATURE_PARITY.md`, `docs/DEVELOPMENT_PROGRESS.md`, `docs/CEASER_CURRENT_STATE.md` | Sole editor/owner. Developer 2 supplies branch-local evidence. |

## Developer 2 — Windows native services

| Owned area | Exact paths | Responsibility |
| --- | --- | --- |
| Audio capture/playback and voice adapter | Proposed `clients/windows/src/services/audio.rs`, `voice.rs`; tests inside `clients/windows/src/services/**` and `clients/windows/tests/windows_services_*.rs` | Reuse existing Python voice and v1 protocol behavior. No GUI edits and no claim of live capability until integration tests pass. |
| Credential storage | Proposed `clients/windows/src/services/credentials.rs`; service tests above | Windows protected store, short-lived secret handling, fail closed. No plaintext config, argv, logs or telemetry. |
| Privacy and consent enforcement | Proposed `clients/windows/src/services/privacy.rs`, `consent.rs`; service tests above | Enforce grants below the UI at capture/transmission/action boundaries. Consent mocks deny and cannot grant real input. |
| Windows input monitor and stop service | Existing `clients/windows/src/win/monitor.rs`; proposed `clients/windows/src/services/interrupt.rs`; service tests above | Own Windows hook/service code and tests. Never swallow user input. A lost monitor while acting must stop safely. |
| Native privacy/window-binding service internals | Existing `clients/windows/src/win/capture.rs`, `clients/windows/src/winlist.rs`, and `clients/windows/src/win/probe.rs` for service-level privacy/exclusion changes | Developer 2 owns changes to these service internals. Preserve current public contracts; coordinate signature changes with the shared custodian first. |
| Branch-local evidence | `docs/DEVELOPER_2_PROGRESS.md` on `feature/windows-services` | Report task IDs, commits, exact test commands/results and blockers to Developer 1. Do not edit central progress. |

## Shared files with a single custodian

| Shared paths | Sole custodian | Coordination rule |
| --- | --- | --- |
| `clients/windows/Cargo.toml`, `clients/Cargo.toml`, `clients/Cargo.lock` | Developer 1 | Developer 2 submits purpose, target/features and test evidence first. Developer 1 applies coordinated manifest/lockfile changes and resolves conflicts. |
| `clients/protocol/**`, `protocol/**` | Developer 1 | Preserve protocol v1. Any extension requires a written proposal, approval and both-side conformance tests before edits. |
| `clients/core/src/session.rs`, `clients/core/src/safety.rs`, other `clients/core/src/**` shared behavior | Developer 1 | Developer 2 proposes integration changes on their branch; no independent semantic changes. Review dry-run, consent and interruption gates. |
| Windows client entrypoints and shared E2E harness | `clients/windows/src/lib.rs`, `clients/windows/src/main.rs`, existing `clients/windows/tests/e2e_windows.rs` | Developer 1 | Developer 2 may propose service additions in separately named owned tests. Existing E2E tests can send global input and are opt-in; do not run without approval. |
| `src/ceaser_nix/server/**`, `src/ceaser_nix/audio/**` | Developer 1 | Shared brain behavior. Propose compatibility changes first and validate cross-platform behavior. |
| `.github/workflows/**` | Developer 1 | Coordinate dependency/build changes and preserve platform jobs. |
| `clients/windows/packaging/**` | Developer 1 | Developer 2 may propose required service payload changes; Developer 1 integrates them. |
| `docs/WINDOWS_INTERFACE_CONTRACTS.md`, root `AGENTS.md` | Developer 1 | Shared contracts/instructions are frozen per checkpoint. Any change requires both developers' review and founder approval before a new checkpoint. |

## Hard boundaries

- Developers work only in their assigned implementation branch. Neither edits or pushes to the other developer's branch.
- Developer 1 does not duplicate native audio, protected storage, privacy/consent enforcement or interruption services.
- Developer 2 does not edit GUI, app-owned state, installer implementation or central progress documents.
- A shared-file change is proposed by the implementer, reviewed by the custodian and other developer, then integrated only by an explicitly approved PR. No automatic merge.
- Mocks may enable independent GUI development, but safety/privacy/consent mocks fail closed and cannot authorize real desktop input.
