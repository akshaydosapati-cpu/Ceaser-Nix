"""Compatibility entry point for ``python -m freefall``."""

from ceaser_nix.cli import main

if __name__ == "__main__":
    raise SystemExit(main())
