"""Product data paths with non-destructive fallback to existing Freefall data."""

from __future__ import annotations

import os
import sys
from pathlib import Path


def legacy_data_dir() -> Path:
    """The former default. Kept in place so existing databases remain usable."""
    return Path.home() / ".freefall"


def product_data_dir() -> Path:
    home = Path.home()
    if sys.platform == "win32":
        root = Path(os.environ.get("LOCALAPPDATA") or home / "AppData" / "Local")
        current = root / "CEASER NIX"
    elif sys.platform == "darwin":
        current = home / "Library" / "Application Support" / "CEASER NIX"
    else:
        root = Path(os.environ.get("XDG_DATA_HOME") or home / ".local" / "share")
        current = root / "ceaser-nix"

    old = legacy_data_dir()
    # Continue using an existing legacy store rather than silently creating a
    # parallel empty database. Never copy, delete, or overwrite user data here.
    return old if old.exists() and not current.exists() else current
