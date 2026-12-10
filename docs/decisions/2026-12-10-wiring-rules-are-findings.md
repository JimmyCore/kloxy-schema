---
title: Wiring rules give findings, they do not refuse a step
status: accepted
---

## Context

The rules in `kxsdk::rules` refuse a step that breaks them (locked, beside the sheet, overlap, joined nets): the
step is rolled back for mouse and AI alike. The wiring rules compare what is wired to a device with what its type
says: voltage and current, L on PE, a signal the connection cannot read, connections the type does not have, a
supply or fuse that feeds more than rated. They rest on catalog data (device types, power of articles) and on
potentials that are often estimates.

## Options

- **Refuse the step:** a wiring fault can never be drawn. But a drawer often adds the load before changing the fuse,
  draws a contact before the type is chosen, and estimated potentials would block correct drawings.
- **Findings in the device check:** the rules run over the model of all sheets ("Geräte prüfen"), the same for
  drawings by mouse, AI and generator; estimates warn, firm values give an error.
- **Findings, and a notice after each step:** as the second, plus the new findings of a step shown at once (status
  line, AI tool result).

## Recommendation

Findings in the device check now; the notice after each step when the rules have proven themselves on real
projects. The rules live in `kxsdk::rules::wiring` and read only the model, so either way they stay in one place.

## Consequences

- `check.devices` lists the wiring findings with their rule (Spannung, Anschlussrolle, Signal, Kontakte, Überlast).
- The core gathers what the rules need of each device (type with chosen options, power of its article).
- A supply's load is the power of the devices on its `+` net over the net's voltage; a fuse's load the devices on its
  outgoing connections (even numbers). Without inner connections the load stops at the next device.
