---
title: Existing terminals are redrawn in place with the company standard
status: accepted
supersedes: 2026-12-08-terminals-to-company-standard.md
---

## Context

Old projects carry terminals of the base library (ETX…) or of another company family. New strips use the terminal
roles of the company standard, so one project mixes two looks.

## Decision

A command "Klemmen auf Firmenstandard" (`term.standard`, also for the AI through `run_command`) redraws every placed
terminal with the symbol of its role: first of a strip, following, N, PE, disconnect, fuse. The project entry stays
(tag, strip, terminal number, article); only drawing, text places and library reference change. A terminal whose new
symbol has another kind or pins at other places is left alone and named. One undo step; a second run changes nothing.

## Consequences

- Projects are not converted on opening; the user runs the command when wanted.
- Devices with a contact mirror are not redrawn in place.
