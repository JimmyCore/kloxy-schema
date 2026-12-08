---
title: Device tags by sheet and path
status: accepted
---

## Decision
- "X3" is the terminal strip (`-X…` by path, terminals numbered within).
- Tags contain sheet and path: sheet first, then letter, then path. A motor on sheet 101 in path 2 is `101M2`.
- The path rule applies to all devices, not only terminals.
- The pattern is configurable per project (default `{blatt}{bk}{pfad}`).
- Accepted as proposed until the user says otherwise: cross references as `/3.4` (IEC 61082), tags freeze once a
  revision is released, new projects get 10 paths per A3 sheet.
