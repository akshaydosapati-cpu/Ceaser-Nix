"""Environment lookup with compatibility for the former FREEFALL_ prefix."""

from __future__ import annotations

import os
from collections.abc import Mapping


def get(name: str, default: str | None = None, *, environ: Mapping[str, str] | None = None) -> str | None:
    """Read the CEASER_NIX_ spelling first, then its legacy spelling.

    Explicit new settings take precedence, including an explicitly empty value.
    Secrets are returned only to the caller and are never logged here.
    """
    source = os.environ if environ is None else environ
    if name in source:
        return source[name]
    if name.startswith("CEASER_NIX_"):
        legacy = "FREEFALL_" + name[len("CEASER_NIX_") :]
        if legacy in source:
            return source[legacy]
    return default
