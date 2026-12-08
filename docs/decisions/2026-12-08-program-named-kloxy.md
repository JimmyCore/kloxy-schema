---
title: The program is called kloxy.exe
status: accepted
---

## Context
The desktop program was built as `msdesk.exe`, a name from the project's start that users should not see.

## Decision
The program binary is `kloxy.exe` (Tauri `mainBinaryName` and a `[[bin]]` target); the installer installs it under
that name. The crate name follows the kx renaming separately.

## Consequences
Scripts, docs and shortcuts start `target\release\kloxy.exe`. An old `msdesk.exe` in `target\release` is stale.
