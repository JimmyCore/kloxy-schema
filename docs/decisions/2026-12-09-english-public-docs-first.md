---
title: Public interface docs are converted to English first
status: accepted
---

## Context
About 4800 comment lines in the Rust crates (about 2700 in `kxcore`) and about 1350 in the frontend are still German.
The rule so far converts the comments of a file when it is edited, which leaves the interfaces that others read
German for a long time.

## Decision
The doc comments of the public interfaces of `kxmodel`, `kxewf` and `kxsdk` are converted in one pass: module heads
and the `///` comments of public items. Everything else, `kxcore` and the frontend included, keeps the rule: comments
are converted when a file is edited.

## Consequences
Someone using the SDK reads English documentation. The pass changes comments only, no identifiers.
