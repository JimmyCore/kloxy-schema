---
title: Show new wiring findings right after each step?
status: accepted
---

## Context

The wiring rules (voltage, role, signal, contacts, overload) give findings only in "Geräte prüfen"
([decision](2026-12-10-wiring-rules-are-findings.md)). A drawer learns of a wrong voltage only when they run the
check.

## Options

- After each step, show the findings the step added (status line, AI tool result); nothing is refused.
- Keep them in the device check only.
- Show them in the device check and as marks on the sheet, without a notice.

## Decision

After each step show the findings the step added (status line, AI tool result); nothing is refused. The device check stays as it is.
