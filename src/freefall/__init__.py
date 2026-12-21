"""Compatibility imports for the former ``freefall`` Python package.

New code should import :mod:`ceaser_nix`. This namespace remains available so
existing applications can keep using their installed integrations.
"""

from ceaser_nix import __version__
from ceaser_nix import __path__ as __path__

__all__ = ["__version__"]
