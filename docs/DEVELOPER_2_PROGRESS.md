# Developer 2 branch progress: M01

## Task

M01 - Production-safe mocks (P0)

## Status

IMPLEMENTED

## Evidence

- `cargo test --locked --manifest-path clients/Cargo.toml -p ceaser-nix-client-core safety::tests::modes_gate_commands` passed: 1 passed, 0 failed.
- `cargo test --locked --manifest-path clients/Cargo.toml -p ceaser-nix-windows --lib` passed: 50 passed, 0 failed.
- Python: focused consent/live tests passed: 4 passed, 0 failed.
- Real Drive is denied by Rust and Python mode gates.
- Real Live providers are denied when no verified grant exists.
- `--fake` is unavailable unless the Windows `test-fakes` feature is enabled.
- Fake consent grant fixtures are compiled only under Rust test builds and fake sinks remain isolated.

## Limitations

- No server-issued Drive/Live grant implementation was added; Drive and real Live therefore remain disabled.
- Swift test/runtime execution was not available in this Windows environment.
