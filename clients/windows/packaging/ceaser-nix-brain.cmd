@echo off
rem Start the bundled CEASER NIX brain on ws://127.0.0.1:8765 (loopback only).
rem Then, in another terminal: ceaser-nix-windows --text "..." [--private APP]
"%~dp0brain\python\python.exe" -B -m ceaser_nix.cli serve %*
